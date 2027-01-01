"""Offline, unmodified update decision code from the available, pinned 4.x source tags."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile

from candidate import HERE, NEXT, ROOT, parse, read, require, sha
sys.path[:0]=[str(NEXT/'tests'),str(NEXT/'bridge')]
from legacy_sources import APP_ID, CHANNEL, NAME
from legacy_lineage import REVISIONS, CONSTANT, inspect_tag
from legacy_channel import CHANNELS, BUILD

SAME = {**CONSTANT,'electron/distributionMode.ts':'b805f7f7c1dbbb1cb7685a191f332ae70a428afc9d9b5f760be23ca006e0927e'}
TS = ('electron/distributionMode.ts','src/services/update.ts','electron/updateManager.ts','electron/portableUpdate.ts')


def tagged():
    return {v:inspect_tag(v,oid,entry_points=True)[0] for v,oid in REVISIONS.items()}


def describe(version,files):
    require(all(sha(files[k])==pin for k,pin in SAME.items()),'Different installation or portable contract')
    app = parse(files['package.json'])
    config = parse(files['electron-builder.json'])
    require(app['version']==version and app['name']=='uefn-entitlement-manager' and config['appId']==APP_ID
            and config['productName']==NAME and config['publish']==[dict(provider='generic',url=CHANNEL)]
            and config['nsis']['perMachine'] is False and config['nsis']['deleteAppDataOnUninstall'] is False
            and not config['win'].get('publisherName'),'Changed legacy provider, identity or retention setting')
    lock = parse(files['package-lock.json'])['packages']
    def dependency(name):
        k = 'node_modules/'+name
        key = 'node_modules/electron-updater/'+k
        module = lock[key if key in lock else k]
        return dict(version=module['version'],integrity=module['integrity'])
    deps = {key:dependency(key) for key in (
            'electron','electron-builder','electron-updater','builder-util-runtime','js-yaml','semver')}
    identity = {k:sha(files[k]) for k in TS}
    tree = sha(json.dumps(identity,sort_keys=True).encode())
    return dict(version=version,commit=REVISIONS[version],tree=tree,inputs=identity,
                entry=sha(files['electron/main.ts']),lock=sha(files['package-lock.json']),modules=deps)


def run():
    tagged_files = tagged()
    rows = [describe(v,files) for v,files in tagged_files.items()]
    for name in ('electron-updater','builder-util-runtime','semver'):
        require(all(r['modules'][name]==rows[0]['modules'][name] for r in rows),'Changed updater dependency')
    runner = read(HERE/'legacy-client.mjs')
    with tempfile.TemporaryDirectory(prefix='utm-tag-check-') as directory:
        root = Path(directory).resolve()
        for row in rows:
            base = root/row['tree']
            for key in TS:
                path = base/key
                path.parent.mkdir(exist_ok=True,parents=True)
                if not path.exists():
                    path.write_bytes(tagged_files[row['version']][key])
                require(sha(read(path))==row['inputs'][key],'Different TypeScript source')
        (root/'package.json').write_text('{"type":"module"}',encoding='utf8')
        (root/'trial.json').write_text(json.dumps(dict(versions=rows,proposal=BUILD,stable=CHANNEL,
                                            archive=CHANNELS['portable'][1])),encoding='utf8')
        code = root/'legacy-client.mjs'
        code.write_bytes(runner)
        env = {k:v for k,v in os.environ.items() if k.upper() in
               ('PATH','SYSTEMROOT','WINDIR','SYSTEMDRIVE','COMSPEC','PATHEXT','LANG','LC_ALL')}
        for key in ('USERPROFILE','APPDATA','LOCALAPPDATA','HOME','TEMP','TMP','TMPDIR'):
            env[key]=str(root)
        child = subprocess.run(['node','--permission','--no-addons','--allow-fs-read='+str(root),
                                '--allow-fs-write='+str(root),code], cwd=root, env=env,
                                stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, timeout=20, check=True)
        observed = parse(child.stdout)
    require([r['version'] for r in observed['results']]==list(REVISIONS) and
            all(r['installedRetry'] is True for r in observed['results']),'Incomplete source cases')
    return dict(format='utm.qa.tagged-updater.1', target=BUILD, interpreter='Node.js',
                scope='tagged TypeScript, injected updater events and inert in-memory HTTP responses',
                assetsExecuted=False,registry=False,editor=False,publication=False,
                drivers={'python':sha(read(Path(__file__))),'node':sha(runner),
                         'tagReader':sha(read(NEXT/'tests/legacy_lineage.py'))},shared=SAME,
                inputs=rows,**observed)


if __name__=='__main__':
    print(json.dumps(run(),sort_keys=True))
