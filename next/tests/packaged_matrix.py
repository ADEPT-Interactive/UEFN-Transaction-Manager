"""Native multi-page run through two restarts, with a shared Windows/Linux verifier.

The desktop is launched by the digest-checked harness, in a new profile each
test. No injected script, actual user catalog, shell registration or paid action.
"""
import json
import os
import subprocess
from pathlib import Path

from matrix_fixture import prepare
from native_pair import NEXT, WINDOWS, unpack, GUI, CLI, digest
from packaged_recovery import isolated


def compare(app, profile, catalog, saved):
    env = {k: os.environ[k] for k in ('SystemRoot', 'WINDIR', 'SystemDrive') if k in os.environ}
    for key in ('APPDATA', 'LOCALAPPDATA', 'USERPROFILE', 'HOME', 'TEMP', 'TMP', 'UEM_AGENT_HOME'):
        env[key] = str(profile)
    if not WINDOWS:
        for key in ('XDG_STATE_HOME', 'XDG_CONFIG_HOME', 'XDG_CACHE_HOME', 'XDG_DATA_HOME'):
            env[key] = str(profile/key)
    env['UEM_TEST_NO_GLOBAL_UEFN_PROBE'] = '1'

    def lab(action, src, doc, status=0):
        file = profile/'Cases.json'
        file.write_text(json.dumps(doc), encoding='utf-8')
        args = [app/CLI, 'lab', action, src, file]
        if action == 'check':
            args.append('--fail-on-change')
        run = subprocess.run(args, cwd=profile, env=env, capture_output=True, timeout=22)
        assert run.returncode == status, (action, run.returncode, run.stderr[:100])
        data = json.loads(run.stdout)
        assert not data['projectWrites'] and not data['realTransactions']
        return data

    player = dict(country='CA', age=18, platform='Windows')
    selected = [dict(offerId=f'provision_{i:02}', case=mode)
                for i in range(1, 13) for mode in ('success', 'cancel')]
    recorded = lab('record_matrix', catalog, dict(scenario=player, cases=selected))
    assert recorded['suite'] == saved and recorded['recorded'] == 24
    assert lab('check', catalog, saved)['matched'] == 24
    after = json.loads(catalog.read_bytes())
    after['entitlements'][11]['priceVBucks'] += 50
    other = profile/'Proposed prices.json'
    other.write_text(json.dumps(after), encoding='utf-8')
    changed = lab('check', other, saved, 1)
    diff = {r['index']: [d['field'] for d in r['differences']]
            for r in changed['checks'] if r['status'] == 'changed'}
    assert changed['matched'] == 22 and changed['changed'] == 2
    assert diff == {22: ['price', 'simulatedVBucks'], 23: ['price']}, diff
    price = after['entitlements'][11]['priceVBucks']
    for row in changed['checks']:
        for change in row.get('differences', []):
            assert (change['expected'], change['actual']) == (price - 50, price), change
    return diff


MATRIX_VIEWS = ('grid', 'review', 'saved', 'search', 'replayed', 'undo', 'verified')


def verify_group(app, profile, catalog, launch):
    """Compare the native GUI's persisted expectations with the CLI from the same package."""
    original = catalog.read_bytes()
    receipts = []
    for phase in ('Save', 'Reopen', 'Verify'):
        launch(phase)
        assert catalog.read_bytes() == original
        stores = list(profile.rglob('Checks/*.json'))
        assert len(stores) == 1
        data = stores[0].read_bytes()
        book = json.loads(data)
        assert book['format'] == 'utm.local-checks.1'
        saved = book['suite']
        assert saved['format'] == 'utm.lab.checks.1'
        if phase == 'Save':
            assert len(saved['checks']) == 24 and book['previous']['checks'] == []
            changed = compare(app, profile, catalog, saved)
        else:
            assert saved['checks'] == [] and book['previous'] is None
        receipts.append(dict(phase=phase, sequence=book['sequence'], saved=len(saved['checks']),
                             digest=digest(data)))
    assert [r['sequence'] for r in receipts] == [1, 2, 2]
    assert receipts[1]['digest'] == receipts[2]['digest']
    assert catalog.read_bytes() == original
    return dict(format='utm.matrix-restart.1', catalog=digest(original), receipts=receipts,
                canceledBeforeSave=True, matched=24, cliExit=[0, 1], changed=changed)


def validate(rec):
    assert rec['release'] is False and rec['target'].startswith('x86_64-pc-windows')
    name = rec['name']
    assert Path(name).name == name and name.startswith('utm5-private-') and name.endswith('.zip')
    archive = NEXT/'target'/name
    assert digest(archive.read_bytes()) == rec['sha256']
    prefix = NEXT/'studio/target'/('matrix-'+rec['sha256'][:16])
    prefix.parent.mkdir(parents=True, exist_ok=True)
    if prefix.with_suffix('.json').exists():
        raise FileExistsError('Keep the existing proof for this package')
    with isolated() as root:
        app = root/'New UTM copy'
        unpack(archive, app, rec)
        profile = root/'Synthetic'
        profile.mkdir()
        (profile/'DISPOSABLE-UTM-TEST').touch()
        catalog = prepare(profile)
        expected = rec['binaries'][GUI]['sha256']
        before = {p.relative_to(app): digest(p.read_bytes()) for p in app.rglob('*') if p.is_file()}

        def launch(phase):
            subprocess.run(['pwsh', '-NoProfile', '-File', NEXT/'tests/packaged-matrix.ps1',
                            app/GUI, profile, expected, prefix, phase], cwd=NEXT, check=True, timeout=140)

        report = verify_group(app, profile, catalog, launch)
        assert before == {p.relative_to(app): digest(p.read_bytes()) for p in app.rglob('*') if p.is_file()}
        views = {}
        for name in MATRIX_VIEWS:
            png = prefix.with_name(prefix.name+'-'+name+'.png')
            frame = png.read_bytes()
            assert frame[:8] == bytes.fromhex('89504e470d0a1a0a') and len(frame) > 10000
            views[png.name] = digest(frame)
        report.update(archive=rec['sha256'], binary=expected, runtime='WebView2',
                      unchangedFiles=len(before), views=views)
        prefix.with_suffix('.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
        print('PASS packaged matrix, cancellation, 24 exact CLI checks, two price differences, '
              'search, replay, undo and two restarts. Source and app unchanged.', rec['sha256'])


if __name__ == '__main__':
    if not WINDOWS or not __debug__:
        raise SystemExit('Use a native Windows Python with assertions enabled.')
    validate(json.loads((NEXT/'target/native-package.json').read_bytes()))
