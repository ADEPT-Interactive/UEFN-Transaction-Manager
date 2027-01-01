"""Verify delivery bytes and reproducibility receipts against independent digests.

This inspector runs on either platform. It never extracts, installs, signs, connects
to a provider or executes the program being examined.
"""
import argparse
import io
import json
from pathlib import Path
import re
import tarfile

from candidate import PIN, TARGET, checksums, pair, parse, read, require, sha, source

MAKENSIS = 'f2b2b7726ac0d4e720dff52bfca11a5518d550fc75ed34a48dc47921527293f0'
EXEC = {'native/utm', 'native/utm-desktop', 'utm-studio', 'user-install.py'}


def wrapper(files, src):
    bundle = {'native/' + name: body for name, body in files.items()}
    for name in ('utm-studio', 'user-install.py', 'README.md'):
        bundle[name] = src['next/studio/distribution/' + name]
    bundle['utm.png'] = src['next/brand/utm-128.png']
    bundle['SHA256SUMS'] = checksums(bundle)
    return bundle


def linux(raw, info, doc, files, src):
    expected = wrapper(files, src)
    root = 'UTM-5-private-linux-x86_64-' + sha(expected['SHA256SUMS'])[:16]
    require(info['name'] == root + '.tar.xz' and info['native'] == doc['sha256'] and
            info['manifestSha256'] == doc['manifestSha256'] and info['archiveBytes'] == len(raw)
            and info['files'] == len(expected) and info['unpackedBytes'] == sum(map(len, expected.values())),
            'Linux wrapper receipt mismatch')
    with tarfile.open(fileobj=io.BytesIO(raw), mode='r:xz') as tar:
        for entry in tar:
            name = entry.name.removeprefix(root + '/')
            require(entry.name == root + '/' + name and name in expected and entry.isfile()
                    and entry.mode == (0o755 if name in EXEC else 0o644), 'Linux wrapper layout or permissions')
            data = expected.pop(name)
            require(entry.size == len(data) and tar.extractfile(entry).read(len(data) + 1) == data,
                    'Linux wrapper changed ' + name)
    require(not expected, 'Missing Linux wrapper input')


def windows(raw, info, doc, src):
    require(info['name'] == 'utm5-private-setup-' + info['sha256'][:16] + '.exe' and
            info['format'] == 'utm.win-private.1' and info['native'] == doc and
            info['registration'] is False and info['release'] is False and info['requiresIsolatedProfile'] is True
            and info['compilerSha256'] == MAKENSIS and info['scriptSha256'] ==
            sha(src['next/studio/windows/native.nsi']) and info['bytes'] == len(raw) and raw.startswith(b'MZ'),
            'Windows file-only setup receipt mismatch')


def rebuild(info, doc, outer):
    require(info['format'] == 'utm.rebuild.1' and
            all(info[key] == doc[key] for key in ('target', 'compiler', 'inputSha256', 'manifestSha256', 'binaries')),
            'Rebuild toolchain, input or program mismatch')
    require(info['identical'] == {
        'native': dict(sha256=doc['sha256'], bytes=doc['archiveBytes']),
        'delivery': dict(sha256=outer['sha256'], bytes=outer['archiveBytes'] if 'linux' in doc['target'] else outer['bytes'])
    }, 'Rebuild did not compare the same two archives')


def verify(folder, native_pin, outer_pin, rebuild_path, rebuild_pin, src):
    doc, files = pair(folder / 'native-package.json', src, native_pin)
    is_linux = 'linux' in doc['target']
    info = parse(read(folder / ('linux-desktop-package.json' if is_linux else 'windows-native-setup.json')))
    require(info['sha256'] == outer_pin and re.fullmatch('[a-f0-9]{64}', outer_pin) and
            re.fullmatch(r'[a-zA-Z0-9_-]+\.(?:tar\.xz|exe)', info['name']), 'Independent delivery pin or filename')
    raw = read(folder / info['name'], 32 * 1024**2)
    require(sha(raw) == outer_pin, 'Delivery digest mismatch')
    if is_linux:
        linux(raw, info, doc, files, src)
    else:
        windows(raw, info, doc, src)
    proof = read(rebuild_path)
    require(sha(proof) == rebuild_pin, 'Rebuild receipt digest mismatch')
    rebuild(parse(proof.decode('utf-8-sig')), doc, info)
    return dict(format='utm.private.delivery-readback.1', source=PIN['sha256'], inputSha256=PIN['inputSha256'],
                version=PIN['version'], target=doc['target'], manifestSha256=doc['manifestSha256'],
                archiveSha256=native_pin, archiveBytes=doc['archiveBytes'], deliverySha256=outer_pin,
                deliveryBytes=len(raw), comparisonReceipt=rebuild_pin, executableBytes=doc['executableBytes'],
                unpackedNativeBytes=doc['unpackedBytes'], outerMembersCompared=is_linux,
                execution=False, installation=False, publication=False)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('--source', type=Path, default=TARGET / PIN['archive'])
    parser.add_argument('--native-sha256', required=True)
    parser.add_argument('--delivery-sha256', required=True)
    parser.add_argument('--comparison', required=True, type=Path)
    parser.add_argument('--comparison-sha256', required=True)
    args = parser.parse_args()
    print(json.dumps(verify(args.folder, args.native_sha256, args.delivery_sha256, args.comparison,
                            args.comparison_sha256, source(args.source)), sort_keys=True))
