"""Prepare isolated human-download candidates. Offline only, no publication or installation."""
import argparse
import io
import json
import os
from pathlib import Path
import platform
import sys
import tarfile
import tempfile

import candidate as c
import delivery
from candidate import HERE, NEXT, TARGET, PIN, checksums, parse, read, require, sha

sys.path.insert(0, str(NEXT))
from distribution import finalize
from package_native import pack_archive

PREFIX = 'UEFN-Transaction-Manager-' + PIN['version']
LINUX_ID = 'utm-studio-5'
LINUX_NAME = PREFIX + '-Linux-x86_64'
WINDOWS_NAME = PREFIX + '-Windows-x64.zip'
SAMPLE = 'next/launch/pass-review/workflow/'
TEMPLATES = 'scripts/utm5-release/manual/'
GUIDES = ('START.md', 'LINUX.md', 'EXAMPLE.md')
EXAMPLES = ['catalog', 'new-player', 'owner', 'selection', 'pass-700', 'preview-plus-50']


def replace_once(text, a, b):
    require(text.count(a) == 1, 'Review changed distribution input ' + a[:42])
    return text.replace(a, b)


def presentation(src):
    # A valid native receipt from a previous pin cannot authorize newer
    # instructions, packaging code or a different Linux menu layout.
    pins = {}
    for name in GUIDES:
        data = src.get(TEMPLATES + name)
        require(data and data == read(HERE / 'manual' / name), 'Missing or changed pinned guide ' + name)
        pins[name] = sha(data)
    for name in ('candidate.py','delivery.py','manual.py','manual_check.py','windows_manual.py',
                 'downloads.py','phase_review.py'):
        require(src.get('scripts/utm5-release/' + name) == read(HERE / name), 'Missing or changed pinned tool ' + name)
    return pins


TRIALS = [
    ('buyer', 'purchase.json', 'lab simulate catalog.json new-player.json', 0),
    ('owned', 'blocked.json', 'lab simulate catalog.json owner.json', 0),
    ('suite', 'checks.json', 'lab record_matrix catalog.json selection.json', 0),
    ('first', 'baseline.json', 'lab check catalog.json checks.json --fail-on-change', 0),
    ('change', 'proposal.json', 'lab check catalog.json checks.json --patch pass-700.json --fail-on-change', 1),
    ('replay', 'replay.json', 'lab check catalog.json checks.json --fail-on-change', 0)
]


def starter(src):
    template = src[TEMPLATES + 'EXAMPLE.md']
    require(template == read(HERE / 'manual/EXAMPLE.md'), 'Example recipe changed')
    intro = template.decode()
    require(intro.count('{{NAMES}}') == 2, 'Expected two sets of input names')
    intro = intro.replace('{{NAMES}}', ' '.join(name + '.json' for name in EXAMPLES))
    windows = '\n'.join(f"        ${key} = Invoke-StoreCheck '{out}' '{cmd}' {status}"
                        for key,out,cmd,status in TRIALS)
    linux = '\n'.join(f"{key} = run('{out}', '{cmd}', {status})" for key,out,cmd,status in TRIALS)
    return replace_once(replace_once(intro, '{{WINDOWS}}', windows), '{{LINUX}}', linux)


def example(src):
    intro = starter(src)
    sections = []
    for item in EXAMPLES:
        name = item + '.json'
        data = src[SAMPLE + name]
        parse(data)
        sections.append('### ' + name + '\n\n' + chr(96)*3 + 'json\n' + data.decode().rstrip('\n') + '\n' + chr(96)*3)
    return replace_once(intro, '{{FILES}}', '\n\n'.join(sections)).encode()


def native_files(doc, original, src):
    version = PIN['version']
    target = doc['target']
    windows = 'windows' in target
    files = {k: v for k, v in original.items() if k not in ('UTM-RELEASE.json', 'SHA256SUMS')}
    files['README.md'] = src[TEMPLATES + 'START.md']
    files['EXAMPLE.md'] = example(src)
    updates = files['OFFLINE-UPDATES.md'].decode()
    files['OFFLINE-UPDATES.md'] = replace_once(updates, 'The preview performs', 'This version performs').encode()
    migration = files['MIGRATION.md'].decode()
    migration = replace_once(migration, 'This private preview has no public update path.',
                             'This manual download leaves the existing Windows updater unchanged.')
    migration = replace_once(migration, 'close the preview and open', 'close UTM 5 and open')
    migration = replace_once(migration, 'The private compatibility host first opens the 4.x dashboard.',
                             'These choices appear only in a separate compatibility build. '
                             'The manual download leaves the 4.x dashboard unchanged.')
    migration = replace_once(migration, 'A registered Windows upgrade and rollback are still awaiting an isolated profile.',
                             'Do not use this archive to replace a registered Windows installation.')
    files['MIGRATION.md'] = migration.encode()
    manifest = finalize(files, version, 'windows' if windows else 'linux', c.LOADERS[target])
    allowed = {'UTM-RELEASE.json', 'SHA256SUMS', 'README.md', 'EXAMPLE.md', 'MIGRATION.md', 'OFFLINE-UPDATES.md'}
    require(set(files) == set(original) | {'EXAMPLE.md'} and
            all(v == original[k] for k, v in files.items() if k not in allowed), 'Runtime or notices changed')
    require(all(len(files[k]) == v['bytes'] and sha(files[k]) == v['sha256'] for k, v in doc['binaries'].items()),
            'Different native executable')
    return files, manifest


def native(doc, original, src):
    windows = 'windows' in doc['target']
    files, manifest = native_files(doc, original, src)
    raw = pack_archive(files, windows)
    require(c.entries(raw, windows) == files, 'Native archive readback')
    name = WINDOWS_NAME if windows else PREFIX + '-Linux-x86_64-native.tar.xz'
    receipt = dict(doc, name=name, sha256=sha(raw), manifestSha256=manifest, files=len(files),
                   archiveBytes=len(raw), unpackedBytes=sum(map(len, files.values())), release=False)
    return files, raw, receipt


def linux_layout(files, src):
    result = delivery.wrapper(files, src)
    # Preserve the verified install/remove algorithms and keep the shipped copy
    # independent from the private test entry. Never overwrite a previous app.
    install = result['user-install.py'].decode()
    install = replace_once(install, 'this private candidate', 'this desktop copy')
    install = replace_once(install, '"utm-studio-5-dev5-private"', '"' + LINUX_ID + '"')
    install = replace_once(install, 'Name=UEFN Transaction Manager 5 (Private)', 'Name=UEFN Transaction Manager 5')
    result['user-install.py'] = install.encode()
    require('def repair():' in install and '"repair": repair' in install,
            'Installer does not support the documented repair workflow')
    intro = src[TEMPLATES + 'LINUX.md'].decode()
    intro = replace_once(intro, '{{ARCHIVE}}', LINUX_NAME + '.tar.xz').replace('{{NAME}}', LINUX_ID)
    require('{{' not in intro, 'Unresolved Linux instructions')
    result['README.md'] = intro.encode()
    del result['SHA256SUMS']
    result['SHA256SUMS'] = checksums(result)
    return result


def linux_tar(layout):
    stream = io.BytesIO()
    with tarfile.open(fileobj=stream, mode='w:xz', preset=4) as tar:
        for name, data in sorted(layout.items()):
            entry = tarfile.TarInfo(LINUX_NAME + '/' + name)
            entry.size = len(data)
            entry.mode = 0o755 if name in delivery.EXEC else 0o644
            tar.addfile(entry, io.BytesIO(data))
    return stream.getvalue()


def check_linux(raw, expected):
    remaining = dict(expected)
    with tarfile.open(fileobj=io.BytesIO(raw), mode='r:xz') as tar:
        for entry in tar:
            root, _, name = entry.name.partition('/')
            require(root == LINUX_NAME and entry.isfile() and name in remaining, 'Unexpected Linux layout')
            require(entry.mode == (0o755 if name in delivery.EXEC else 0o644), 'Linux permissions')
            wanted = remaining.pop(name)
            require(entry.size == len(wanted) and tar.extractfile(entry).read(len(wanted) + 1) == wanted,
                    'Linux readback failed')
    require(not remaining, 'Incomplete desktop package')


def prepare(doc, original, src, delivery_proof):
    require(delivery_proof['format'] == 'utm.private.delivery-readback.1'
            and delivery_proof['source'] == PIN['sha256'] and delivery_proof['target'] == doc['target']
            and delivery_proof['archiveSha256'] == doc['sha256'] and delivery_proof['publication'] is False
            and doc['release'] is False and doc['inputSha256'] == PIN['inputSha256'], 'Wrong source pair')
    guides = presentation(src)
    files, raw, receipt = native(doc, original, src)
    outputs = {receipt['name']: raw}
    primary = receipt['name']
    layout = files
    if 'linux' in doc['target']:
        layout = linux_layout(files, src)
        outer = linux_tar(layout)
        check_linux(outer, layout)
        primary = LINUX_NAME + '.tar.xz'
        outputs[primary] = outer
    record = dict(format='utm.manual.candidate.1', publishable=False, installed=False,
                  stableUpdater=False, version=PIN['version'], source=PIN['sha256'], input=PIN['inputSha256'],
                  original=delivery_proof, native=receipt, name=primary,
                  sha256=sha(outputs[primary]), bytes=len(outputs[primary]),
                  extractedBytes=sum(map(len, layout.values())), entries=len(layout),
                  files={k: sha(v) for k, v in outputs.items()},
                  presentation=guides)
    outputs['SHA256SUMS'] = checksums(outputs)
    outputs['review.json'] = (json.dumps(record, sort_keys=True, indent=2) + '\n').encode()
    return record, outputs


def write_new(directory, outputs, verify_only=False):
    require(directory.parent.resolve() == TARGET.resolve() and directory.name.startswith('manual-review-'),
            'Keep manual candidates in the private target')
    if not verify_only and not os.path.lexists(directory):
        with tempfile.TemporaryDirectory(prefix='manual-prep-', dir=TARGET) as temp:
            staged = Path(temp) / 'checked'
            staged.mkdir()
            for k, b in outputs.items():
                require(k == Path(k).name and k not in ('.', '..'), 'Output name')
                with (staged / k).open('xb') as writer:
                    writer.write(b)
                    writer.flush()
                    os.fsync(writer.fileno())
                require(read(staged / k, 32 * 1024**2) == b, 'Private output verification failed')
            require(not os.path.lexists(directory), 'Output exists')
            staged.rename(directory)
    require(directory.is_dir() and directory.resolve() == directory.absolute() and
            {p.name for p in directory.iterdir()} == set(outputs) and
            all(read(directory / k, 32 * 1024**2) == v for k, v in outputs.items()), 'Existing result differs')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--native-sha256', required=True)
    parser.add_argument('--delivery-sha256', required=True)
    parser.add_argument('--comparison', type=Path, required=True)
    parser.add_argument('--comparison-sha256', required=True)
    parser.add_argument('--verify-only', action='store_true')
    parser.add_argument('--extracted', action='store_true', help='Source-only lane without a Git object database')
    parser.add_argument('--source', type=Path, default=TARGET / PIN['archive'])
    args = parser.parse_args()
    src = c.source(args.source, checkout=not args.extracted, extracted=args.extracted)
    proof = delivery.verify(args.folder, args.native_sha256, args.delivery_sha256, args.comparison,
                            args.comparison_sha256, src)
    doc, payload = c.pair(args.folder / 'native-package.json', src, args.native_sha256)
    require(platform.machine().lower() in ('amd64', 'x86_64') and (
        (sys.platform == 'win32' and 'windows' in doc['target']) or
        (sys.platform == 'linux' and 'linux' in doc['target'] and os.getuid() != 0)), 'Prepare on the target host')
    record, outputs = prepare(doc, payload, src, proof)
    path = TARGET / ('manual-review-' + sha(outputs['review.json'])[:16])
    write_new(path, outputs, args.verify_only)
    print(json.dumps(dict(folder=path.name, reviewSha256=sha(outputs['review.json']),
                          archive=record['name'], archiveSha256=record['sha256'],
                          manifestSha256=record['native']['manifestSha256'], publishable=False)))


if __name__ == '__main__':
    main()
