"""Compare fixed-toolchain native packages. This never runs an installer or a payload."""
import argparse
import json
from pathlib import Path
import sys
import tempfile
from native_pair import CLI, GUI, NEXT, WINDOWS, digest, unpack
sys.path.insert(0, str(NEXT))
from release_build import GNU, LINUX, MSVC, inspect, private_paths


def require(ok, note):
    if not ok:
        raise ValueError(note)


def artifact(folder, record, size):
    filename = record['name']
    require(Path(filename).name == filename and ':' not in filename and '\\' not in filename, 'Invalid name')
    file = folder / filename
    require(file.is_file() and not file.is_symlink() and file.resolve().parent == folder, 'Unexpected output path')
    require(file.stat().st_size == record[size] < 128 * 1024 * 1024, 'Unexpected size')
    require(digest(file.read_bytes()) == record['sha256'], 'Unexpected artifact digest')
    return file


def checked(folder, tmp, roots, with_delivery):
    meta = json.loads((folder / 'native-package.json').read_bytes())
    require(meta['target'] in ([GNU, MSVC] if WINDOWS else [LINUX]), 'Compare on the native host')
    native = artifact(folder, meta, 'archiveBytes')
    unpack(native, tmp, meta)
    for name in (CLI,GUI):
        inspect((tmp / name).read_bytes(), meta['target'], roots)
    result = {'native': native}
    if with_delivery:
        if WINDOWS:
            other = json.loads((folder / 'windows-native-setup.json').read_bytes())
            require(other.get('registration') is False and other.get('release') is False
                    and other.get('requiresIsolatedProfile') is True and other['native'] == meta,
                    'Expected the unregistered native test setup for this pair')
        else:
            other = json.loads((folder / 'linux-desktop-package.json').read_bytes())
            require(other['native'] == meta['sha256'] and other['manifestSha256'] == meta['manifestSha256'],
                    'Expected the matching Linux desktop archive')
        result['delivery'] = artifact(folder, other, 'bytes' if WINDOWS else 'archiveBytes')
    return meta, result


def compare(first, second, with_delivery):
    if not __debug__:
        raise ValueError('Python assertions required')
    first, second = first.resolve(strict=True), second.resolve(strict=True)
    require(not first.samefile(second), 'Supply two distinct build folders')
    roots = private_paths(first.parent) + private_paths(second.parent)
    with tempfile.TemporaryDirectory(prefix='utm-compare-builds-') as temp:
        a, paths_a = checked(first, Path(temp)/'first', roots, with_delivery)
        b, paths_b = checked(second, Path(temp)/'second', roots, with_delivery)
        require(a['compiler'] == b['compiler'] and a['target'] == b['target'], 'Different build toolchains')
        require(a.get('inputSha256') == b.get('inputSha256'), 'Different native source inputs')
        require(a['binaries'].keys() == b['binaries'].keys(), 'Different program inventories')
        for name in a['binaries']:
            left, right = [Path(temp)/d/name for d in ('first','second')]
            require(left.read_bytes() == right.read_bytes(), name+' differs')
        require(a['manifestSha256'] == b['manifestSha256'], 'Native manifests differ')
        files = {}
        for key, path in paths_a.items():
            other = paths_b[key]
            require(not path.samefile(other), 'Compare independently written files')
            require(path.read_bytes() == other.read_bytes(), key+' archive bytes differ')
            files[key] = dict(sha256=digest(path.read_bytes()), bytes=path.stat().st_size)
        return dict(format='utm.rebuild.1',compiler=a['compiler'],target=a['target'],inputSha256=a.get('inputSha256'),
                    binaries=a['binaries'],manifestSha256=a['manifestSha256'],identical=files)


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('first',type=Path,help='First next/target directory')
    cli.add_argument('second',type=Path,help='Second next/target directory')
    cli.add_argument('--delivery',dest='with_delivery',action='store_true',help='Include the native private setup or Linux desktop archive')
    print(json.dumps(compare(**vars(cli.parse_args())),indent=2))
