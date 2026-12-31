"""Exercise a manual Linux download built from two independent public CI checkouts.

The read-only job reconstructs the reviewed member inventory from Git, never
requests a private ZIP, and exports only the verified Linux customer download
and fixed-schema receipts. No screenshots, environment, profiles or log files.
"""
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile

import candidate as c
import check_dispatch
import delivery
import downloads
import manual
import manual_check as checks
import phase_review
from candidate import NEXT, TARGET, PIN, parse, read, require, sha

sys.path.insert(0, str(NEXT))
from source_snapshot import collect

LINUX = 'x86_64-unknown-linux-gnu'
BUILD = 'linux-desktop-package.json'
COMPARE = 'compare-desktop.json'


def encode(obj):
    return (json.dumps(obj, sort_keys=True, indent=2, allow_nan=False) + '\n').encode()


def new_file(path, data):
    with path.open('xb') as f:
        f.write(data)
    require(read(path, 32 * 1024**2) == data, 'Incomplete delivery file')


def command(root, *args):
    subprocess.run(args, cwd=root, check=True, stdin=subprocess.DEVNULL, timeout=1500)


def verified_tree():
    require(__debug__ and sys.platform == 'linux' and platform.machine() == 'x86_64'
            and os.getuid() != 0 and not os.environ.get('WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS')
            and os.environ['CARGO_NET_OFFLINE'] == 'true', 'Use the unprivileged, offline Linux job')
    descriptor = os.environ['REVIEWED_DESCRIPTOR']
    run = check_dispatch.check(descriptor, LINUX)
    require(run['checkedCommit'] == os.environ['GITHUB_SHA'], 'CI commit changed')
    src = collect()
    check_dispatch.match(src, read(c.DESCRIPTOR), descriptor)
    c.git_members(src, 'HEAD')
    return src


def prepare(comparison, comparison_hash):
    src = verified_tree()
    baseline = parse(read(TARGET / 'native-package.json'))
    wrapper = parse(read(TARGET / BUILD))
    proof = delivery.verify(TARGET, baseline['sha256'], wrapper['sha256'],
                            comparison, comparison_hash, src)
    doc, content = c.pair(TARGET / 'native-package.json', src, proof['archiveSha256'])
    review, outputs = manual.prepare(doc, content, src, proof)
    pin = sha(outputs['review.json'])
    folder = TARGET / ('manual-review-' + pin[:16])
    manual.write_new(folder, outputs)
    checks.review(folder, pin, doc, content, src)
    print('Independent manual review SHA-256', pin, flush=True)
    return src, doc, content, review, folder, pin


def run_phase(phase, src, doc, original, folder, pin):
    receipt, files = checks.review(folder, pin, doc, original, src)
    out = checks.observations(phase, receipt['sha256'])
    print('Checking manual phase', phase, flush=True)
    if phase == 'cli':
        info = checks.exercise_cli(folder, receipt, None, src)
    else:
        # weston-test.sh calls python3 by name. Use the same distro Python
        # as this driver so its AT-SPI bindings are also present in the child.
        original_path = os.environ['PATH']
        try:
            os.environ['PATH'] = '/usr/bin:' + original_path
            info = checks.linux_ui(phase, files, src, out)
        finally:
            os.environ['PATH'] = original_path
    checks.review(folder, pin, doc, original, src)
    report = checks.phase_result(phase, receipt, pin, info)
    return checks.write_phase(out, report), out


def main():
    # Only a verified, independently built pair can enter the package comparison.
    verified_tree()
    command(NEXT, sys.executable, '-B', 'studio/distribution/package.py')
    command(NEXT, sys.executable, '-B', 'tests/verify_linux_release.py')
    with tempfile.TemporaryDirectory(prefix='utm-second-') as temp:
        other = Path(temp) / 'clean'
        command(c.ROOT, 'git', 'worktree', 'add', '--quiet', '--detach', str(other),
                os.environ['GITHUB_SHA'])
        second = other / 'next'
        command(other, sys.executable, '-B', 'scripts/utm5-release/check_dispatch.py',
                '--descriptor-sha256', os.environ['REVIEWED_DESCRIPTOR'])
        for script in (('release_build.py', 'cli'), ('release_build.py', 'studio'),
                       ('package_native.py',), ('tests/native_pair.py',),
                       ('studio/distribution/package.py',), ('tests/verify_linux_release.py',)):
            command(second, sys.executable, '-B', *script)
        comp = TARGET / COMPARE
        output = subprocess.check_output([sys.executable, '-B', 'tests/compare_builds.py',
                                          str(TARGET), str(second / 'target'), '--delivery'], cwd=NEXT)
        new_file(comp, output)
        compare_hash = sha(output)
        print('Independent native and desktop comparison SHA-256', compare_hash, flush=True)
        src, doc, original, review, folder, pin = prepare(comp, compare_hash)
        command(other, sys.executable, '-B', 'scripts/utm5-release/ci_linux.py',
                '--second', str(comp), compare_hash)
        record = checks.compare(folder, second / 'target' / folder.name, pin, doc, original, src)
    archive = folder / review['name']
    raw = encode(record)
    asset = downloads.asset('linux', raw, sha(raw), archive, src)
    # The graphical phases each use their own temporary profile and display.
    # Collect all failures in one run. Never export a partial set of observations.
    phases, failed = [], []
    for name in phase_review.LINUX:
        try:
            phases.append(run_phase(name, src, doc, original, folder, pin))
        except subprocess.CalledProcessError as error:
            print('Failed package phase', name, 'exit', error.returncode, flush=True)
            failed.append(name)
    for extra in ('interruption-x11', 'saved-x11', 'matrix-x11'):
        # Use the same distro interpreter as python3-gi and the AT-SPI bindings.
        result = subprocess.run(['sh', 'tests/linux_release.sh', extra], cwd=NEXT, timeout=480,
                                env=dict(os.environ, PATH='/usr/bin:' + os.environ['PATH'], MESA_SHADER_CACHE_DISABLE='true'))
        if result.returncode:
            print('Failed restart phase', extra, 'exit', result.returncode, flush=True)
            failed.append(extra)
    require(not failed, 'Failed Linux phases: ' + ', '.join(failed))
    layout = c.entries(read(archive, 32 * 1024**2), False, prefix=manual.LINUX_NAME + '/',
                       executable=delivery.EXEC)
    summary = phase_review.collect(record, src, phases, layout)
    require(not summary['missing'] and summary['archive'] == asset['sha256'], 'Incomplete Linux proof')
    require(verified_tree() == src, 'Inputs changed during the run')
    checks.review(folder, pin, doc, original, src)
    payload = read(archive, 32 * 1024**2)
    require(sha(payload) == asset['sha256'], 'Archive changed')
    output = TARGET / 'checked-download'
    output.mkdir()
    values = {asset['name']: payload, 'linux-comparison.json': raw,
              'linux-observations.json': encode(summary), 'linux-rebuild.json': read(comp)}
    for name, body in values.items():
        new_file(output / name, body)
        print('CHECKED', name, len(body), sha(body), flush=True)
    require(set(p.name for p in output.iterdir()) == set(values), 'Unexpected export file')


if __name__ == '__main__':
    if len(sys.argv) == 4 and sys.argv[1] == '--second':
        prepare(Path(sys.argv[2]), sys.argv[3])
    else:
        require(len(sys.argv) == 1, 'Unexpected arguments')
        main()
