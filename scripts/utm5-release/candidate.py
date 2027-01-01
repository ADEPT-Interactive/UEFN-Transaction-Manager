"""Check a private source or product receipt offline. This never builds or authorizes publication."""
import argparse
from hashlib import sha256
import io
import json
from pathlib import Path
import re
import stat
import subprocess
import sys
import tarfile
import tomllib
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
NEXT = ROOT / 'next'
TARGET = NEXT / 'target'
DESCRIPTOR = HERE / 'candidate.json'
PIN = json.loads(DESCRIPTOR.read_bytes()) if DESCRIPTOR.is_file() else {}
BASE = '6f5d504dcd8bba5c438b82d014b314b11f49ae01'
LOADERS = {'x86_64-pc-windows-gnu': 'webview2-dynamic', 'x86_64-pc-windows-msvc': 'webview2-static',
           'x86_64-unknown-linux-gnu': 'webkitgtk-4.1'}
LOADER_PIN = '86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5'

# Digests of original MPL members in the locked crate, before packaging or grouping.
MPL_NAME = 'option-ext-0.2.0'
MPL_ARCHIVE = '04744f49eae99ab78e0d5c0b603ab218f515ea8cfe5a456d7629ad883a3b6e7d'
MPL = {
    'Cargo.toml': 'ecd67cb17a0586f1406b7d494ef93191ed8ebf149db46667a7778052d94e1e6c',
    'Cargo.toml.orig': '202b034590ddf9857aaa639982f7fa8d0b2d36abc4e8223b0211bcd104e34180',
    'LICENSE.txt': '66a3107d5ad6a058aab753eaac2047ccb2ed0e39465dd0fe5844da3e300d5172',
    'README.md': '4778f769203e879f816c7b8538f427dd542755fe2efde9ee2193815b199c8648',
    'src/impl.rs': '2f0b6f0421c4d37b1a8f0412cf71e9720cb8c5ddcec61ac802474e40ab8a3f9b',
    'src/lib.rs': '5a0a1fb2ca896a06bcbc32024c8fe64be682170585be6313ba3ff2a87672d1fc',
}


def require(value, message):
    if not value:
        raise ValueError(message)


def sha(data):
    return sha256(data).hexdigest()


def read(path, limit=1024 * 1024):
    info = path.lstat()
    require(stat.S_ISREG(info.st_mode) and not getattr(info, 'st_file_attributes', 0)
            & stat.FILE_ATTRIBUTE_REPARSE_POINT and info.st_size <= limit, 'Expected an ordinary bounded file')
    return path.read_bytes()


def unique(pairs):
    out = {}
    for k, value in pairs:
        require(k not in out, 'Repeated JSON key')
        out[k] = value
    return out


def parse(data):
    return json.loads(data, object_pairs_hook=unique)


def checksums(files):
    return ''.join(sha(b) + '  ' + k + '\n' for k, b in sorted(files.items())).encode()


def input_records(files):
    fixed = ('Cargo.toml', 'desktop/Cargo.toml', 'studio/build.rs', 'studio/renderer_names.rs',
             'studio/assets/utm-placeholder.png', 'brand/utm-mark.svg', 'brand/utm-128.png',
             'brand/utm.ico', 'tests/catalog.json', 'studio/Cargo.toml', 'Cargo.lock',
             'desktop/Cargo.lock', 'studio/Cargo.lock', 'release_build.py')
    inputs = {k: files['next/' + k] for k in fixed}
    inputs['LICENSE'] = files['LICENSE']
    inputs.update({k[5:]: v for k, v in files.items() if k.startswith(
        ('next/src/', 'next/desktop/src/', 'next/studio/src/', 'next/agent-skill/'))})
    return len(inputs), sha(b''.join(k.encode() + b'\0' + sha256(v).digest() for k, v in sorted(inputs.items())))


def input_digest(files):
    count, digest = input_records(files)
    require(count == PIN['inputs'], 'Different native input set')
    return digest


def git_members(files, commit, autocrlf=None):
    require(commit == 'HEAD' or re.fullmatch('[0-9a-f]{40}',commit), 'Use a full Git revision')
    names = sorted(files)
    require(all(re.fullmatch(r'[.a-zA-Z0-9_@/-]+', name) for name in names), 'Ambiguous batch path')
    args = ['git', '--no-replace-objects']
    if autocrlf is None:
        request = ''.join(commit + ':' + name + '\n' for name in names)
        args += ['cat-file','--batch']
        label = 'Reviewed Git revision'
    else:
        request = ''.join(commit + ':' + name + ' ' + name + '\n' for name in names)
        args += ['-c','core.autocrlf=' + autocrlf,'cat-file','--filters','--batch']
        label = 'Git autocrlf=' + autocrlf
    stream = subprocess.check_output(args, cwd=ROOT, input=request.encode())
    offset = 0
    for name in names:
        end = stream.find(b'\n', offset)
        header = stream[offset:end].split()
        require(len(header) == 3 and header[1] == b'blob', 'Source must be committed ' + name)
        expected = files[name] + b'\n'
        require(int(header[2]) == len(files[name]) and stream.startswith(expected, end + 1),
                label + ' differs at ' + name)
        offset = end + 1 + len(expected)
    require(offset == len(stream), 'Unexpected Git output')


def checkout_filters(files):
    # Attribute listings miss platform-specific conversion and mixed endings.
    for setting in ('false','true'):
        git_members(files,'HEAD',setting)


def approved_descriptor(expected):
    body = read(DESCRIPTOR)
    require(re.fullmatch('[0-9a-f]{64}',expected or '') and sha(body)==expected and parse(body)==PIN,
            'Expected the independently approved source descriptor')
    return PIN


def approved_source(archive, expected_sha, expected_index):
    body = read(archive, 8 * 1024**2)
    require(sha(body) == expected_sha, 'Source ZIP mismatch')
    index = read(archive.with_suffix('.SHA256SUMS'))
    require(sha(index) == expected_index, 'Detached manifest mismatch')
    with zipfile.ZipFile(io.BytesIO(body)) as z:
        rows = z.infolist()
        require(len(rows) < 2048 and sum(i.file_size for i in rows) <= 32 * 1024**2 and
                len({i.filename.casefold() for i in rows}) == len(rows), 'Ambiguous source member count')
        for entry in rows:
            require(re.fullmatch(r'[.a-zA-Z0-9_@/-]+', entry.filename)
                    and not {'', '.', '..', '.git', 'target', 'node_modules'}.intersection(entry.filename.lower().split('/'))
                    and entry.external_attr >> 16 in (0o100644, 0o100755)
                    and entry.file_size <= 2**21, 'Unexpected source member')
        files = {entry.filename: z.read(entry) for entry in z.infolist()}
    require(files.pop('SHA256SUMS', None) == index == checksums(files), 'Source member digest')
    return files, len(body), len(index)


def descriptor(files, commit, expected_sha, size, index):
    require(re.fullmatch('[0-9a-f]{40}', commit) and re.fullmatch('[0-9a-f]{64}', expected_sha)
            and type(size) is int and 0 < size <= 8*1024**2, 'Unexpected source identity')
    require('scripts/utm5-release/candidate.json' not in files, 'A source pin must be detached')
    locks = {k: sha(v) for k, v in sorted(files.items()) if k.endswith('Cargo.lock')}
    require(set(locks) == {'next/' + d + 'Cargo.lock' for d in ('', 'desktop/', 'studio/', 'linux/')},
            'Expected all four locks')
    versions = {tomllib.loads(files[k[:-4]+'toml'].decode())['package']['version'] for k in locks}
    require(versions == {'5.0.0'}, 'Different release')
    count, inputs = input_records(files)
    meta = dict(format='utm.private.source.1', version='5.0.0', commit=commit, stableBase=BASE,
                archive='utm-source-' + expected_sha[:16] + '.zip', bytes=size, sha256=expected_sha,
                manifestBytes=len(index), manifestSha256=sha(index), entries=len(files), inputs=count,
                inputSha256=inputs, locks=locks)
    return (json.dumps(meta, indent=2) + '\n').encode()


def describe(archive, commit, expected_sha, expected_index):
    require(re.fullmatch('[0-9a-f]{40}', commit) and archive.name == 'utm-source-' + expected_sha[:16] + '.zip',
            'Expected the reviewed commit and source filename')
    files, size, _ = approved_source(archive, expected_sha, expected_index)
    return descriptor(files, commit, expected_sha, size, checksums(files)), files


def initialize(archive, commit, expected_sha, expected_index, expected_pin):
    data, files = describe(archive, commit, expected_sha, expected_index)
    require(sha(data) == expected_pin, 'The independent commit and archive pin did not match')
    for name, raw in files.items():
        require(read(ROOT / name, 2**21) == raw, 'Different extracted input ' + name)
    if not DESCRIPTOR.exists():
        with DESCRIPTOR.open('xb') as f:
            f.write(data)
    require(read(DESCRIPTOR) == data, 'Keep the prior pin intact and use a clean extraction')
    return parse(data)


def source(archive, checkout=False, extracted=False):
    require(PIN and PIN['stableBase'] == BASE, 'Initialize the checked extraction with the approved pin')
    files, size, index_size = approved_source(archive, PIN['sha256'], PIN['manifestSha256'])
    require((size,index_size,len(files)) == (PIN['bytes'],PIN['manifestBytes'],PIN['entries']), 'Source member count')
    require({k: sha(v) for k, v in files.items() if k.endswith('Cargo.lock')} == PIN['locks'], 'Cargo lock changed')
    for lock in PIN['locks']:
        manifest = files[lock[:-4] + 'toml']
        require(tomllib.loads(manifest.decode())['package']['version'] == PIN['version'], 'Version drift')
    require(input_digest(files) == PIN['inputSha256'], 'Different native build inputs')
    if checkout:
        # Permit later review tools outside the pinned archive, never changed product bytes.
        subprocess.run(['git', 'merge-base', '--is-ancestor', PIN['stableBase'], PIN['commit']], cwd=ROOT, check=True)
        subprocess.run(['git', 'merge-base', '--is-ancestor', PIN['commit'], 'HEAD'], cwd=ROOT, check=True)
        tracked = subprocess.check_output(['git', 'ls-files', '--cached', '--others', '--exclude-standard', '-z',
                                           '--', 'next', '.github/workflows/utm5-offline.yml'], cwd=ROOT)
        extra = [p.decode() for p in tracked.split(b'\0') if p and not p.startswith(b'next/launch/')
                 and p.decode() not in files]
        require(not extra, 'Unexpected source inputs outside this pin')
        git_members(files, PIN['commit'])
        checkout_filters(files)
    if checkout or extracted:
        for name, data in files.items():
            require(read(ROOT / name, 2**21) == data, 'Different checkout input ' + name)
        # A source-only runner has no Git history. Recompute the native input
        # set on disk too, so extra source files cannot silently join the build.
        sys.path.insert(0, str(NEXT))
        try:
            from release_build import source_id
        finally:
            sys.path.pop(0)
        require(source_id() == PIN['inputSha256'], 'Unexpected production build inputs in the extraction')
    return files


def entries(raw, windows, *, prefix='', executable=('utm', 'utm-desktop')):
    # No member extraction, links, multipart archives, duplicate paths or oversized input.
    result = {}
    folded = set()
    total = 0
    with (zipfile.ZipFile(io.BytesIO(raw)) if windows else
          tarfile.open(fileobj=io.BytesIO(raw), mode='r:xz')) as arc:
        for item in (arc.infolist() if windows else arc):
            name = item.filename if windows else item.name
            if prefix:
                require(not windows and name.startswith(prefix), 'Incorrect desktop archive root')
                name = name[len(prefix):]
            size = item.file_size if windows else item.size
            require((not windows or item.orig_filename == name)
                    and re.fullmatch(r'[a-zA-Z0-9_@. /()+-]+', name)
                    and all(part and not part.endswith((' ', '.')) for part in name.split('/'))
                    and name.casefold() not in folded, 'Archive member name')
            folded.add(name.casefold())
            total += size
            require(0 <= size <= 32 * 1024**2 and total <= 64 * 1024**2 and len(folded) <= 4096, 'Archive size')
            if windows:
                require(not item.is_dir() and stat.S_IFMT(item.external_attr >> 16) in (0, stat.S_IFREG), 'ZIP link')
                result[name] = arc.read(item)
            else:
                require(item.isfile() and item.mode == (0o755 if name in executable else 0o644),
                        'Linux file type or permissions')
                result[name] = arc.extractfile(item).read(size + 1)
            require(len(result[name]) == size, 'Invalid member size')
    return result


def attribution_index(files, src):
    """Cross-check the shipped index against the exact reviewed graphs, without Cargo."""
    dependencies = {}
    for role in ('core', 'studio'):
        report = parse(files['audit/' + role + '.json'])
        for row in report['packages']:
            name = row['package'].replace(' v', '-')
            if 'MPL-' in row['license'] or name == MPL_NAME:
                require(name==MPL_NAME and row['license']=='MPL-2.0' and row['archiveSha256']==MPL_ARCHIVE,
                        'Review changed MPL dependency')
            require(dependencies.setdefault(name, row['license']) == row['license'], 'Inconsistent crate license')
    needed = {}
    for name in dependencies:
        if name.startswith(('webview2-com-', 'dlopen2-', 'dlopen2_derive-')):
            key = 'webview2-rs-LICENSE.txt' if name.startswith('webview2-') else 'dlopen2-LICENSE.txt'
            needed[(name, key)] = src['next/notices/' + key]
    data = files['licenses/crates.txt']
    data.decode('utf8')
    header = (b'UTM 5 - Third-party notices\n\nEach group applies to the packages and original '
              b'files immediately above it.\n')
    # A license body is verbatim, so a line of equals alone is not a boundary.
    sections = re.split(rb'\n={72}\n(?=[a-zA-Z0-9+_.-]+/[^/\r\n]+ \()', data)
    require(sections[0] == header and len(sections) > 1, 'Missing third-party notice index')
    indexed, owners, unicode_owners, bodies = set(), set(), set(), set()
    for group in sections[1:]:
        labels, gap, body = group.partition(b'\n\n')
        require(gap and body.endswith(b'\n') and body.strip() and body not in bodies, 'Empty or repeated license group')
        bodies.add(body)
        for label in labels.decode().split('\n'):
            path, sep, expression = label.partition(' (')
            name, slash, key = path.partition('/')
            require(slash and key and '/' not in key and '\\' not in key and sep and name in dependencies
                    and expression == dependencies[name] + ')' and (name, key) not in indexed,
                    'Invalid or duplicate license attribution')
            indexed.add((name, key))
            owners.add(name)
            if name == MPL_NAME:
                require(key=='LICENSE.txt' and sha(body[:-1])==MPL[key],'Changed MPL license')
            if body.startswith(b'UNICODE LICENSE V3'):
                unicode_owners.add(name)
            if (name, key) in needed:
                require(needed.pop((name, key)) == body[:-1], 'Changed repository license')
    require(owners == set(dependencies) and not needed and
            {k for k, v in dependencies.items() if 'Unicode-3.0' in v} <= unicode_owners,
            'Missing dependency attribution')
    sources = set()
    if MPL_NAME in dependencies:
        for suffix, pin in MPL.items():
            if suffix=='LICENSE.txt':
                continue
            key = f'licenses/{MPL_NAME}/{suffix}.txt'
            require(sha(files.get(key,b''))==pin,'Changed or missing MPL source '+suffix)
            sources.add(key)
    return sources


def verify_pair(files, receipt, src):
    platform = receipt['target']
    loader = LOADERS[platform]
    windows = 'windows' in platform
    require(receipt['format'] == 'utm.packaging.1' and receipt['profile'] == 'release' and
            receipt['hostRuntimeIncluded'] is False and receipt['release'] is False and
            receipt['inputSha256'] == PIN['inputSha256'], 'Expected the private native archive of this exact source')
    require(receipt['files'] == len(files) and receipt['unpackedBytes'] == sum(map(len, files.values())),
            'Payload accounting')
    require(files['SHA256SUMS'] == checksums({k: v for k, v in files.items() if k != 'SHA256SUMS'}), 'Payload hashes')
    manifest = files['UTM-RELEASE.json']
    require(sha(manifest) == receipt['manifestSha256'], 'Native manifest pin')
    listing = [dict(path=k, size=len(v), sha256=sha(v)) for k, v in sorted(files.items())
               if k not in ('SHA256SUMS', 'UTM-RELEASE.json')]
    expected_manifest = dict(format='utm.offline.1', product='UEFN Transaction Manager',
            os='windows' if windows else 'linux', arch='x86_64', version=PIN['version'], loader=loader, files=listing)
    # The Rust offline reader re-encodes and compares the bytes, not just the JSON values.
    require(manifest == json.dumps(expected_manifest, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode(),
            'Native manifest identity or member set')
    wanted = {'utm.exe', 'utm-desktop.exe'} if windows else {'utm', 'utm-desktop'}
    if loader == 'webview2-dynamic':
        wanted.add('WebView2Loader.dll')
        require(sha(files['WebView2Loader.dll']) == LOADER_PIN, 'Wrong WebView2 loader')
    for k, v in files.items():
        if k in wanted:
            require(v.startswith(b'MZ' if windows else b'\x7fELF'), 'Wrong native executable type')
        else:
            require(not v.startswith((b'MZ', b'\x7fELF')) and
                    not k.lower().endswith(('.exe', '.dll', '.so', '.node', '.asar', '.js', '.cjs', '.py', '.sh')),
                    'Unexpected program in payload')
    require(receipt['binaries'] == {k: dict(bytes=len(files[k]), sha256=sha(files[k])) for k in wanted}
            and receipt['executableBytes'] == sum(len(files[k]) for k in wanted), 'Binary identity')
    # The source descriptor pins all four locks. The archive distributes the CLI
    # and Studio only. Check both reports in full, including unexpected entries.
    expected_audits = {}
    for role, folder in [('core', 'next/'), ('studio', 'next/studio/')]:
        expected_audits['audit/' + role + '.lock'] = src[folder + 'Cargo.lock']
        expected_audits['audit/' + role + '.json'] = src['next/audit/' + platform + '/' + role + '.json']
    require({k: v for k, v in files.items() if k.startswith('audit/')} == expected_audits,
            'Different locked dependencies or feature review')
    documents = {'LICENSE', 'DEPENDENCIES.md', 'MIGRATION.md', 'OFFLINE-UPDATES.md', 'README.md',
                 'CONTRACT.md', 'QA.md', 'AGENTS-HTTP.md'}
    for key in documents:
        expected = 'LICENSE' if key == 'LICENSE' else 'next/' + ('PORTABLE.md' if key == 'README.md' else key)
        require(files[key] == src[expected], 'Unexpected document ' + key)
    require(receipt['noticesBytes'] == sum(len(v) for k, v in files.items() if k.startswith('licenses/'))
            and all(files[k] for k in ('licenses/crates.txt', 'licenses/COPYRIGHT-library.html',
                                       'licenses/rust/MIT.txt', 'licenses/rust/Apache-2.0.txt')),
            'Missing release notices')
    fixed = {'licenses/crates.txt', 'licenses/COPYRIGHT-library.html', 'SHA256SUMS', 'UTM-RELEASE.json'}
    fixed.update(attribution_index(files, src))
    if windows:
        for name in ('WebView2-1.0.3800.47-LICENSE.txt', 'WebView2-1.0.3800.47-NOTICE.txt'):
            require(files['licenses/' + name] == src['next/notices/' + name], 'Missing WebView2 terms')
            fixed.add('licenses/' + name)
    for key in set(files) - fixed - wanted - documents - set(expected_audits):
        require(re.fullmatch(r'licenses/rust/[A-Za-z0-9_.+-]+\.txt', key) and files[key].strip(),
                'Unreviewed package member')
    # Import our own pinned verifier, never any code in the payload.
    require(read(NEXT / 'notice_index.py') == src['next/notice_index.py'], 'Notice verifier drift')
    sys.path.insert(0, str(NEXT))
    try:
        from notice_index import restore
    finally:
        sys.path.pop(0)
    index = files['licenses/COPYRIGHT-library.html']
    original = restore(index)
    require(receipt['rustNotices'] == dict(originalBytes=len(original), indexedBytes=len(index),
                                            originalSha256=sha(original)), 'Rust notice recovery')


def pair(path, src, expected):
    doc = parse(read(path))
    target = doc['target']
    require(target in LOADERS and re.fullmatch('[a-f0-9]{64}', expected) and doc['sha256'] == expected,
            'The independently supplied package SHA-256 must match the receipt')
    windows = 'windows' in target
    name = 'utm5-private-' + target + '-' + expected[:16] + ('.zip' if windows else '.tar.xz')
    require(doc['name'] == name, 'Native archive name')
    raw = read(path.parent / name, 32 * 1024**2)
    require(sha(raw) == expected and len(raw) == doc['archiveBytes'], 'Native archive mismatch')
    files = entries(raw, windows)
    verify_pair(files, doc, src)
    return doc, files


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('archive', type=Path, nargs='?', default=TARGET / PIN['archive'] if PIN else None)
    mode = ap.add_mutually_exclusive_group()
    mode.add_argument('--checkout', action='store_true')
    mode.add_argument('--extracted', action='store_true')
    mode.add_argument('--initialize', metavar='PIN_SHA256')
    ap.add_argument('--commit')
    ap.add_argument('--archive-sha256')
    ap.add_argument('--manifest-sha256')
    ap.add_argument('--native-receipt', type=Path)
    ap.add_argument('--native-sha256')
    args = ap.parse_args()
    pins = (args.initialize, args.commit, args.archive_sha256, args.manifest_sha256)
    if not args.archive or (any(pins) and not all(pins)):
        ap.error('Supply the source ZIP and all four independent values to initialize an extraction')
    if args.initialize:
        if args.native_receipt or args.native_sha256:
            ap.error('Check packages separately after initializing the source')
        print(json.dumps(initialize(args.archive, args.commit, args.archive_sha256, args.manifest_sha256,
                                    args.initialize), sort_keys=True))
        return
    if bool(args.native_receipt) != bool(args.native_sha256):
        ap.error('Supply both the native-package.json path and an independent native digest')
    src = source(args.archive, args.checkout, args.extracted)
    result = dict(commit=PIN['commit'], source=PIN['sha256'], inputs=input_digest(src),
                  files=len(src), locks=len(PIN['locks']), checkout=args.checkout,
                  extracted=args.extracted, publication=False)
    if args.native_receipt:
        doc, _ = pair(args.native_receipt, src, args.native_sha256)
        result.update(native=doc['sha256'], target=doc['target'], manifest=doc['manifestSha256'])
    print(json.dumps(result, sort_keys=True))


if __name__ == '__main__':
    main()
