"""Exercise the tagged picker and settings codecs only, on disposable files.

No Electron host, editor, discovery scan, native addon, service or registry.
Requires a local Git checkout with the selected historical tags and Node 26.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from candidate import NEXT, ROOT, parse, read, require, sha
from registered_checks import AGENT_SETTING, OLD, make_project, remembered_project, same_project

sys.path.insert(0, str(NEXT / 'tests'))
from legacy_sources import SOURCES
from legacy_lineage import REVISIONS


def git(*args):
    return subprocess.check_output(['git', '--no-replace-objects', *args], cwd=ROOT,
                                   env=dict(os.environ,GIT_NO_LAZY_FETCH='1',GIT_TERMINAL_PROMPT='0'))


def declared(text, name):
    match = re.findall(r'^(?:export )?function ' + name + r'\(.*?^\}', text, re.M | re.S)
    require(len(match) == 1, 'Review tagged function ' + name)
    return match[0]


def constant(text, name):
    matches = re.findall(r'^const ' + name + ' = [^\n]+;$', text, re.M)
    require(len(matches)==1, 'Review tagged value ' + name)
    return matches[0]


def readers(version):
    revision = REVISIONS[version]
    require(git('rev-parse', 'v' + version + '^{commit}').decode().strip() == revision,
            'The local tag is different')
    inputs = {}

    def take(name):
        body = git('show', revision + ':' + name)
        inputs[name] = sha(body)
        return body.decode()

    picker, server = take('electron/projectDiscovery.ts'), take('server/index.ts')
    parts = ["import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';",
             "import crypto from 'node:crypto'; import assert from 'node:assert/strict';"]
    for key in ('TITLE_PATTERN','PYTHON_ENABLED_PATTERN','MAX_CACHE_PROJECTS','MAX_CACHE_ROOTS'):
        parts.append(constant(picker, key))
    if "from '../shared/assetMount.js'" in picker:
        parts.append(declared(take('shared/assetMount.ts'), 'isProjectMount'))
    else:
        parts.extend([constant(picker, k) for k in ('VALID_MOUNT','ROOT_PLUGIN_PATTERN')])
    if "from '../shared/pythonEnablement.js'" in picker:
        helper = take('shared/pythonEnablement.ts')
        # 4.5.x has only the boolean reader. 4.6.0 delegates to the new
        # state-valued helper and 4.6.1 calls that helper directly.
        if 'projectPythonEnablementState(' in helper:
            parts.append(declared(helper, 'projectPythonEnablementState'))
        if 'projectPythonIsEnabled(' in picker:
            parts.append(declared(helper, 'projectPythonIsEnabled'))
    for key in ('cleanRawPath','normalizedPathKey','canonicalProjectPath','sourceLabel','readProject',
                'emptyCache','defaultDiscoveryCachePath','boundedPathList','readDiscoveryCache','writeDiscoveryCache'):
        parts.append(declared(picker,key))
    for key in ('stateRoot', 'agentIntegrationStatePath'):
        parts.append(constant(server,key))
    for key in ('loadAgentIntegrationState', 'saveAgentIntegrationState'):
        parts.append(declared(server,key))
    return '\n'.join(parts), inputs


EXERCISE = """
assert(!process.permission.has('child') && !process.permission.has('addons') && !process.permission.has('net'));
const home = process.cwd();
const project = readProject(path.join(home, 'Aurora', 'Aurora.uefnproject'), 'browse', false, undefined,
                            detail => {throw Error(detail.split('\\n')[0].replaceAll(home,'<fixture>'))});
assert(project && project.utmInitialized && !project.isActive && !project.firstRunBlocker);
assert.equal(project.name, 'Aurora');
assert.equal(project.assetMount, 'Aurora');
assert.equal(project.contentDirectory, path.join(home, 'Aurora', 'Plugins', 'Aurora', 'Content'));
assert.equal(defaultDiscoveryCachePath(), path.join(stateRoot, 'project-discovery.json'));
assert.deepEqual(readDiscoveryCache(), emptyCache());
const p = project.projectFile;
const history = {version:1, projectPaths:[p], manuallySelectedPaths:[p], roots:[home]};
assert.equal(writeDiscoveryCache({...history, projectPaths:[p,p]}),true);
assert.deepEqual(readDiscoveryCache(),history);
assert.deepEqual(loadAgentIntegrationState(),{port:8001});
saveAgentIntegrationState({port:51347});
assert.deepEqual(loadAgentIntegrationState(),{port:51347});
const raw = fs.readFileSync(agentIntegrationStatePath);
fs.writeFileSync(agentIntegrationStatePath,'{"port":0}');
assert.deepEqual(loadAgentIntegrationState(),{port:8001});
fs.writeFileSync(agentIntegrationStatePath,raw);
process.stdout.write(JSON.stringify({node:process.versions.node, mount:project.assetMount,
     selected:readDiscoveryCache().manuallySelectedPaths.length, port:loadAgentIntegrationState().port}));
"""


def run(version):
    functions, inputs = readers(version)
    fixtures = {k:read(ROOT / k) for k in ('next/tests/legacy-preset.fixture','next/tests/dynamic.fixture')}
    with tempfile.TemporaryDirectory(prefix='utm-legacy-pref-') as tmp:
        root = Path(tmp).resolve()
        original = make_project(root,fixtures)
        runner = root / 'settings.mts'
        runner.write_bytes((functions + '\n' + EXERCISE).encode())
        env = {k:v for k,v in os.environ.items() if k.upper() in
               ('PATH','PATHEXT','SYSTEMROOT','WINDIR','SYSTEMDRIVE','COMSPEC','LANG','LC_ALL')}
        for key in ('USERPROFILE','APPDATA','LOCALAPPDATA','HOME','TEMP','TMP','TMPDIR'):
            env[key] = str(root)
        child = subprocess.run(['node','--permission','--no-addons','--allow-fs-read='+str(root),
                                '--allow-fs-write='+str(root),runner], stdout=subprocess.PIPE,
                               stdin=subprocess.DEVNULL, env=env, cwd=root, timeout=18, check=True)
        result = parse(child.stdout)
        require(result['node'].startswith('26.') and result['mount']=='Aurora' and
                result['selected']==1 and result['port']==51347, 'Legacy project or port mismatch')
        state = root / OLD
        remembered_project(read(state/'project-discovery.json'),next(iter(original)))
        require(read(state/'agent-integration.json') == AGENT_SETTING, 'Tagged port file changed')
        same_project(original)
        return dict(version=version, commit=REVISIONS[version], files=inputs,
                    selectedSourceSha256=sha(functions.encode()), **result)


if __name__ == '__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--versions',nargs='+',choices=REVISIONS,default=list(SOURCES))
    versions=p.parse_args().versions
    require(len(set(versions))==len(versions),'Choose each version once')
    cases = [run(version) for version in versions]
    print(json.dumps(dict(format='utm.qa.legacy-settings.1', cases=cases, installed=False, editor=False,
                          fixtureSettingSha256=sha(AGENT_SETTING), publication=False,
                          driver=sha(read(Path(__file__)))), sort_keys=True))
