"""Read-only Cargo pin checks. Use --static for source inspection without running Cargo."""
import argparse
import json
from pathlib import Path
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import audit

ROOTS = {'core': ROOT, 'desktop': ROOT / 'desktop', 'studio': ROOT / 'studio'}
TARGETS = ('x86_64-pc-windows-gnu', 'x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu')


def check(ok, error):
    if not ok:
        raise ValueError(error)


def manifest(path):
    return tomllib.loads((path / 'Cargo.toml').read_text('utf8'))['package']


def verify(target, static):
    version = manifest(ROOT)['version']
    reviewed = set()
    for role, root in {**ROOTS, 'linux': ROOT / 'linux'}.items():
        package = manifest(root)
        lock = (root / 'Cargo.lock').read_bytes()
        packages = tomllib.loads(lock.decode())['package']
        pins = {(p['name'], p['version']): p.get('checksum') for p in packages}
        check(package['version'] == version and (package['name'], version) in pins, role + ' version')
        check(all(ver == version for (_, ver), digest in pins.items() if not digest), role + ' path pin')
        if role == 'linux':
            continue  # compatibility host has no production binary in this payload
        report = json.loads((ROOT / 'audit' / target / (role + '.json')).read_bytes())
        check(report['target'] == target and report['format'] == 'utm.dependencies.2', role + ' target')
        check(report['lockSha256'] == audit.digest(lock), role + ' lock')
        check(report['tree'][0] == package['name'] + ' v' + version, role + ' root')
        reviewed.add((report['rustsec'], report['archiveSha256']))
        rows = report['packages']
        check(len({r['package'] for r in rows}) == len(rows) > 0, role + ' duplicate or absent package')
        for row in rows:
            key = tuple(row['package'].split(' v'))
            check(pins[key] and row['archiveSha256'] == pins[key], role + ' registry checksum')
            check(row['license'] in audit.ACCEPT or (key == ('option-ext', '0.2.0') and
                  row['license'] == 'MPL-2.0'), role + ' unreviewed license ' + key[0])
        if not static:
            actual = audit.graph(root, target)
            # Compare the resolved graph and every enabled feature. Cargo's text
            # tree can change its display order with host and workspace paths.
            expected = [{k: v for k, v in row.items() if k != 'patched'} for row in rows]
            check(actual['packages'] == expected, role + ' resolved packages, licenses or features')
            print(target, role, len(rows), 'packages, rendered tree exact:', actual['tree'] == report['tree'])
    check(len(reviewed) == 1, 'Use one RustSec revision for every role')
    documentation = (ROOT / 'DEPENDENCIES.md').read_text('utf8')
    check(all(token in documentation for token in next(iter(reviewed))), 'Review database mismatch')
    print(target, 'locked inputs', version, 'static only' if static else 'resolved offline')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('target', choices=TARGETS)
    parser.add_argument('--static', action='store_true')
    options = parser.parse_args()
    verify(options.target, options.static)
