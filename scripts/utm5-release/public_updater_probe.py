"""Inert public bridge updater SDK check, independent of the historical 4.6.1 probe."""
import json
from pathlib import Path
from candidate import parse, read, require, sha
from updater_probe import trial, refused_publisher, fixture

ROOT = Path(__file__).resolve().parents[2]
LOCK_SHA256 = '1a2f9e76fca9cef67ea405b10ce8480d67dfeb595aebe8ebf32cc21b6f71d7b7'

def sdk_check():
    data=read(ROOT/'package-lock.json',2**22).replace(b'\r\n',b'\n')
    lock=parse(data)
    require(sha(data)==LOCK_SHA256 and lock['version']=='4.7.0' and
            lock['packages']['']['version']=='4.7.0','Not the independently pinned bridge SDK')
    for module in ('electron-updater','builder-util-runtime','js-yaml','semver'):
        package='node_modules/'+module
        actual=parse(read(ROOT/package/'package.json'))
        require(actual['name']==module and actual['version']==lock['packages'][package]['version'],
                'Bridge updater dependency differs from its lock')
    return lock['packages']['node_modules/electron-updater']['version']

def main():
    version=sdk_check()
    results=[trial(ROOT,version,old) for old in ('4.6.1','4.6.0','4.3.2')]
    print(json.dumps(dict(format='utm.qa.public-bridge-updater-js.1',updater=version,
        bridgeLockSha256=LOCK_SHA256,rejection=refused_publisher(ROOT,version),
        fixtureSha256=sha(fixture().payload),adapter='node-loopback',results=results,
        registered=False,installerExecuted=False,nativeClient=False,production=False),indent=2))
if __name__=='__main__':
    main()
