"""Build native distribution executables without embedding the caller's profile.

Run from next with Python 3.11+. Plain cargo commands still work for development.
This path builds only the native host with the locked local crate cache.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import tempfile
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
GNU = 'x86_64-pc-windows-gnu'
MSVC = 'x86_64-pc-windows-msvc'
LINUX = 'x86_64-unknown-linux-gnu'


# The two executables are built by separate commands. Never package a partial
# rebuild with an older binary that happens to carry the same product version.
SOURCE_DIRS = ('src', 'desktop/src', 'studio/src', 'agent-skill')
STUDIO_INPUTS = ('Cargo.toml', 'desktop/Cargo.toml', 'studio/build.rs', 'studio/renderer_names.rs',
                 'studio/assets/utm-placeholder.png', 'brand/utm-mark.svg', 'brand/utm-128.png',
                 'brand/utm.ico', 'tests/catalog.json')


def source_id(root=ROOT):
    files = {name:root/name for name in (*STUDIO_INPUTS, 'studio/Cargo.toml', 'Cargo.lock',
             'desktop/Cargo.lock', 'studio/Cargo.lock', 'release_build.py')}
    files['LICENSE'] = root.parent/'LICENSE'
    for folder in SOURCE_DIRS:
        for path in (root/folder).rglob('*'):
            if path.is_symlink():
                raise ValueError('Release inputs cannot be symbolic links.')
            if path.is_file() and '__pycache__' not in path.parts and path.suffix != '.pyc':
                files[path.relative_to(root).as_posix()] = path
    h = hashlib.sha256()
    for name, path in sorted(files.items()):
        if path.is_symlink() or not path.is_file():
            raise ValueError('Invalid release input '+name)
        h.update(name.encode('utf8') + b'\0' + hashlib.sha256(path.read_bytes()).digest())
    return h.hexdigest()


def build_receipt(name, data, inputs, compiler):
    return dict(format='utm.native.build.1', name=name, sha256=hashlib.sha256(data).hexdigest(),
                inputSha256=inputs, rustcSha256=hashlib.sha256(compiler.encode()).hexdigest())


def check_build(path, data, inputs, compiler):
    stamp = path.with_suffix('.build.json')
    if not stamp.is_file() or stamp.is_symlink() or (
            json.loads(stamp.read_bytes()) != build_receipt(path.name, data, inputs, compiler)):
        raise ValueError('Stale or incomplete native build. Rebuild the CLI and Studio from the same source.')


def private_paths(root=ROOT):
    home = Path.home().resolve()
    cargo = Path(os.environ.get('CARGO_HOME') or home/'.cargo').absolute()
    # The last matching rustc source prefix wins. Give the most specific
    # directories stable names regardless of nesting or workspace depth.
    paths = {}
    for folder, alias in [(home, '/user'), (cargo, '/cargo'), (root, '/utm')]:
        for p in (folder.absolute(), folder.resolve()):
            if p == p.parent:
                raise ValueError('Choose a separate user, Cargo cache and source directory.')
            paths[str(p)] = alias
            paths[p.as_posix()] = alias
    return sorted(paths.items(), key=lambda pair: len(pair[0]))


def flags(target, paths):
    if target not in (GNU, MSVC, LINUX):
        raise ValueError('Unsupported release toolchain.')
    args = []
    for source, replacement in paths:
        if any(char in source for char in '\x1f\r\n'):
            raise ValueError('Invalid source path.')
        args.append(f'--remap-path-prefix={source}={replacement}')
    if target == GNU:
        args.append('-Clink-arg=-Wl,--no-insert-timestamp')
    elif target == MSVC:
        args.append('-Clink-arg=/Brepro')
    return '\x1f'.join(args)


def inspect(data, target, paths=None):
    if not data.startswith(b'MZ' if target in (MSVC, GNU) else b'\x7fELF'):
        raise ValueError('Unexpected executable format.')
    if target in (MSVC, GNU):
        if len(data) < 64:
            raise ValueError('Truncated Windows executable.')
        start = struct.unpack_from('<I', data, 60)[0]
        if start + 24 > len(data) or data[start:start+4] != b'PE\x00\x00':
            raise ValueError('Invalid Windows header.')
        # /Brepro on MSVC uses a deterministic identifier in this field.
        if target == GNU and struct.unpack_from('<I', data, start+8)[0] != 0:
            raise ValueError('Windows timestamp found. Rebuild with release_build.py.')
    lower = data.lower()
    for source, _ in (private_paths() if paths is None else paths):
        forms = {source, source.replace('\\','/'), source.replace('\\','\\\\')}
        for form in forms:
            for encoding in ['utf-8', 'utf-16-le']:
                if form.encode(encoding).lower() in lower:
                    raise ValueError('Local builder path found. Rebuild with release_build.py.')


def studio_manifest(text):
    """Transfer the existing profile tables intact to the virtual workspace."""
    import tomllib
    sections = [[], []]
    profile = False
    for line in text.splitlines(keepends=True):
        if line.lstrip().startswith('['):
            profile = line.lstrip().startswith('[profile.')
        sections[profile].append(line)
    package, profiles = map(''.join, sections)
    workspace = ('[workspace]\nresolver="2"\nmembers=["next/studio"]\n'
                 'exclude=["next","next/desktop"]\n\n' + profiles)
    # Avoid accidentally altering the profile or features when the TOML changes.
    original = tomllib.loads(text)
    release = original.pop('profile', {})
    if (tomllib.loads(package) != original or 'release' not in release or
            tomllib.loads(workspace)['profile'] != release):
        raise ValueError('Review the release workspace and Studio manifest.')
    return package, workspace


def stage_studio(directory, root=ROOT):
    # Standalone Cargo builds include absolute paths in the crate identity of
    # ../desktop and .., even with rustc path remapping. A common parent makes
    # all three identities relative. Only Studio is a member, so this preserves
    # its exact lockfile and does not enable the optional legacy host.
    package, workspace = studio_manifest((root/'studio/Cargo.toml').read_text('utf8'))
    (directory/'Cargo.toml').write_text(workspace, encoding='utf8', newline='\n')
    shutil.copyfile(root/'studio/Cargo.lock', directory/'Cargo.lock')
    shutil.copyfile(root.parent/'LICENSE', directory/'LICENSE')
    stage = directory/'next'
    for name in SOURCE_DIRS:
        shutil.copytree(root/name, stage/name, ignore=shutil.ignore_patterns('__pycache__','*.pyc'))
    for name in STUDIO_INPUTS:
        file = stage/name
        file.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(root/name, file)
    (stage/'studio/Cargo.toml').write_text(package, encoding='utf8', newline='\n')
    return stage


def studio_tree(root, env):
    tree = subprocess.check_output(
        ['cargo', 'tree', '--manifest-path', 'studio/Cargo.toml', '--locked', '--offline',
         '--prefix', 'depth', '-e', 'normal,build', '--format', '{p} {f}'], cwd=root, env=env)
    return tree.replace(os.fsencode(root), b'ROOT')


def compile_package(manifest, name, base, output, target, env):
    args = ['--manifest-path', manifest, '--target-dir', str(output),
            '--release', '--locked', '--offline', '-j1']
    if target != GNU:
        subprocess.run(['cargo', 'build', *args], cwd=base, env=env, check=True)
        return

    # GNU ld sorts .idata import records by *input file name*. The absolute
    # order of sysroot and target directories changes across Windows drives.
    # Keep the compiler's unchanged import archives beside (and sorted before)
    # Cargo's release outputs. Scope the extra search path to the final binary.
    libs = Path(subprocess.check_output(['rustc', '--print', 'target-libdir'],
                                       text=True).strip())/'self-contained'
    archives = sorted(libs.glob('*.a'))
    if 'libkernel32.a' not in {p.name for p in archives}:
        raise ValueError('Expected the GNU toolchain with self-contained Windows import libraries.')
    output.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output, prefix='00-gnu-') as temp:
        for lib in archives:
            if not lib.is_file() or lib.is_symlink():
                raise ValueError('Expected regular GNU import archives.')
            shutil.copyfile(lib, Path(temp)/lib.name)
        subprocess.run(['cargo', 'rustc', *args, '--bin', name, '--', '-Lnative='+temp],
                       cwd=base, env=env, check=True)


def build_studio(env, target):
    target_dir = ROOT/'studio/target'
    target_dir.mkdir(exist_ok=True)
    # Keep only Cargo's normal outputs. No temporary sources are shipped.
    with tempfile.TemporaryDirectory(prefix='ws-', dir=target_dir) as tmp:
        stage = stage_studio(Path(tmp))
        if studio_tree(ROOT, env) != studio_tree(stage, env):
            raise ValueError('The Studio release dependency or feature graph changed.')
        compile_package('studio/Cargo.toml', 'utm-desktop', stage, target_dir, target, env)


def build(component):
    if not __debug__:
        raise ValueError('Keep Python assertions enabled for distribution checks.')
    compiler = subprocess.check_output(['rustc', '-vV'], text=True)
    target = compiler.split('host: ')[1].splitlines()[0]
    if (sys.platform, target) not in [('win32', GNU), ('win32', MSVC), ('linux', LINUX)]:
        raise ValueError('Use the native x86-64 toolchain.')
    for key in ['RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CARGO_BUILD_TARGET',
                'CARGO_TARGET_DIR', 'DOCS_RS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER']:
        if os.environ.get(key):
            raise ValueError(f'Use a standard release shell without {key}.')
    paths = private_paths()
    env = dict(os.environ, CARGO_BUILD_JOBS='1', CARGO_NET_OFFLINE='true',
               CARGO_ENCODED_RUSTFLAGS=flags(target, paths), SOURCE_DATE_EPOCH='1798502400')
    manifest, name = {'cli': ('Cargo.toml', 'utm'),
                      'studio': ('studio/Cargo.toml', 'utm-desktop')}[component]
    file = ROOT / Path(manifest).parent / 'target/release' / (name if target == LINUX else name+'.exe')
    stamp = file.with_suffix('.build.json')
    stamp.unlink(missing_ok=True)
    inputs = source_id()
    if component == 'studio':
        build_studio(env, target)
    else:
        compile_package(manifest, name, ROOT, ROOT/'target', target, env)
    data = file.read_bytes()
    inspect(data, target, paths)
    if inputs != source_id():
        raise ValueError('Source changed during the release build. Rebuild the native pair.')
    with stamp.open('x', encoding='utf8', newline='\n') as f:
        json.dump(build_receipt(file.name, data, inputs, compiler), f, sort_keys=True)
        f.write('\n')
    print(file.name, len(data), hashlib.sha256(data).hexdigest(), 'build path checks passed')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('component', choices=['cli','studio'])
    build(parser.parse_args().component)
