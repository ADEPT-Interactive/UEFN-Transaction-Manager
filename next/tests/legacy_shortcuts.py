"""Exercise the tagged 4.6.1 local .lnk repair steps on disposable files.
No registration, shell folders, shortcut activation, notification or unpin action.
Use MAKENSIS + the cached x86-unicode WinShell.dll already reviewed for this build.
"""
import json, os, subprocess, sys, tempfile
from pathlib import Path as P
from legacy_sources import APP_ID, NAME, ROOT, hash_file, require, sha, tagged

RENAME_BASE='d88c6dd010a1e61dbfabb29641ff5916fd16eea8'
MAKENSIS='f2b2b7726ac0d4e720dff52bfca11a5518d550fc75ed34a48dc47921527293f0'
PLUGIN='9be85b986ea66a6997dde658abe82b3147ed2a1a3dcb784bb5176f41d22815a6'
INCLUDE='37af9935c914154f07bd1d3dac5a929d7811ffdd11b27297cf5dfda4a94422d0'

SCRIPT=r'''
Unicode true
RequestExecutionLevel user
SilentInstall silent
!include LogicLib.nsh
!define ROOT "@ROOT@"
!define APP_ID "@APP@"
!define APP_DESCRIPTION "Temporary UTM link check"
!define isNoDesktopShortcut '"$skipDesktop" == "1"'
!addplugindir /x86-unicode "@PLUGINS@"
Name "Temporary UTM shortcut check"
OutFile "link-test.exe"
Var appExe
Var oldStartMenuLink
Var oldDesktopLink
Var newStartMenuLink
Var newDesktopLink
Var skipDesktop

!macro createMenuDirectory
 CreateDirectory "${ROOT}\Menu"
!macroend
@MACRO@

Section
 IfFileExists "${ROOT}\DISPOSABLE-UTM-TEST" +3 0
 SetErrorLevel 23
 Quit
 StrCpy $appExe "${ROOT}\Programs\@NEW@.exe"
 StrCpy $oldStartMenuLink "${ROOT}\Menu\@OLD@.lnk"
 StrCpy $oldDesktopLink "${ROOT}\Desk\@OLD@.lnk"
 StrCpy $newStartMenuLink "${ROOT}\Menu\@NEW@.lnk"
 StrCpy $newDesktopLink "${ROOT}\Desk\@NEW@.lnk"
 StrCpy $skipDesktop "0"
 IfFileExists "${ROOT}\no-desktop" 0 +2
 StrCpy $skipDesktop "1"
 IfFileExists "${ROOT}\same-name" 0 +3
 StrCpy $oldStartMenuLink "$newStartMenuLink"
 StrCpy $oldDesktopLink "$newDesktopLink"
 SetOutPath "${ROOT}\Programs"
 !insertmacro customInstall
SectionEnd
'''

def material():
    read=lambda p:json.loads(subprocess.check_output(['git','show',RENAME_BASE+':'+p],cwd=ROOT))
    require(read('package.json')['version']=='4.0.1','Wrong historic fixture')
    original=read('electron-builder.json')
    previous=original['productName']
    require(previous==original['nsis']['shortcutName']==original['executableName']=='UEFN Entitlement Manager','Renamed link')
    require(APP_ID==original['appId'],'Original AppUserModelID')
    include=tagged('4.6.1','electron/installer.nsh')
    require(sha(include)==INCLUDE and tagged('4.6.0','electron/installer.nsh')==include,'Unexpected shortcut macro')
    lines=include.decode().splitlines()
    suppressed=[s for s in lines if 'WinShell::UninstShortcut' in s or 'SHChangeNotify' in s]
    require(len(suppressed)==3,'Review shell changes')
    local='\n'.join(s for s in lines if s not in suppressed)
    require(local.count('WinShell::SetLnkAUMI')==2 and local.count('CreateShortCut')==2,'Shortcut creation changed')
    return previous,local

def main():
    require(os.name=='nt' and __debug__ and len(sys.argv)==3,'Use Windows, MAKENSIS and WinShell.dll')
    compiler,plugin=[P(x).resolve(strict=True) for x in sys.argv[1:]]
    require(hash_file(compiler).hexdigest()==MAKENSIS and hash_file(plugin).hexdigest()==PLUGIN,'Review changed tools')
    old,macro=material()
    with tempfile.TemporaryDirectory(prefix='utm-links-') as d:
        root=P(d).resolve()
        require(root.parent==P(tempfile.gettempdir()).resolve() and root.name.startswith('utm-links-'),'Wrong root')
        guard=root/'DISPOSABLE-UTM-TEST'
        # Build-time paths and names only. The compiled fixture has no command-line path option.
        literal=lambda p:str(p).replace('$','$$')
        nsis=SCRIPT.replace('@MACRO@',macro).replace('@ROOT@',literal(root)).replace('@PLUGINS@',literal(plugin.parent))
        nsis=nsis.replace('@NEW@',NAME).replace('@OLD@',old).replace('@APP@',APP_ID)
        (root/'links.nsi').write_text(nsis,encoding='utf-8-sig')
        env={k:os.environ[k] for k in ('SystemRoot','SystemDrive','WINDIR','COMSPEC','NUMBER_OF_PROCESSORS','PROCESSOR_ARCHITECTURE','PATHEXT') if k in os.environ}
        env.update({k:d for k in ('APPDATA','USERPROFILE','LOCALAPPDATA','HOME','TEMP','TMP')})
        env.update(PATH=str(P(env['SystemRoot'])/'System32'))
        def run(*argv):
            return subprocess.run(argv,env=env,cwd=root,capture_output=True,check=True,timeout=35)
        def ps(body):
            return run(P(env['SystemRoot'])/'System32/WindowsPowerShell/v1.0/powershell.exe','-NoProfile','-NonInteractive','-Command',
                       "$ErrorActionPreference='Stop';$w=New-Object -ComObject WScript.Shell;"+body).stdout
        try:run(compiler,'/V2','links.nsi')
        except subprocess.CalledProcessError as e:
            print((e.stdout+e.stderr).decode('utf-8',errors='replace')[-600:]);raise
        folders=[root/'Menu',root/'Desk',root/'Programs']
        for folder in folders:folder.mkdir()
        for n in (NAME,old):(root/'Programs'/(n+'.exe')).write_bytes(b'Non-executable shortcut target')
        def apply():run(root/'link-test.exe')
        denied=subprocess.run([root/'link-test.exe'],env=env,cwd=root,timeout=35)
        require(denied.returncode==23 and not any(any(p.iterdir()) for p in folders[:2]),'Marker guard')
        guard.write_bytes(b'utm.private.links.1')
        def seed(which):
            env['FIXTURE_NAME']=which
            ps(r"""foreach($where in 'Menu','Desk'){
               $l=$w.CreateShortcut((Join-Path $PWD ($where+'\'+$env:FIXTURE_NAME+'.lnk')))
               $l.TargetPath=Join-Path $PWD 'Programs\UEFN Entitlement Manager.exe'
               $l.Arguments='--stale-test-argument';$l.Save()
            }""")
        def verify():
            data=json.loads(ps(r"""$sh=New-Object -ComObject Shell.Application
            $info=foreach($n in 'Menu','Desk'){
               $folder=Join-Path $PWD $n
               $name='UEFN Transaction Manager.lnk'
               $link=$w.CreateShortcut((Join-Path $folder $name))
               $aumid=$sh.NameSpace($folder).ParseName($name).ExtendedProperty('System.AppUserModel.ID')
               [pscustomobject]@{target=$link.TargetPath;args=$link.Arguments;appId=$aumid}
            }
            $info|ConvertTo-Json -Compress"""))
            assert len(data)==2
            for info,folder in zip(data,folders):
                assert P(info['target'])==root/'Programs'/(NAME+'.exe') and info['args']=='' and info['appId']==APP_ID,info
                assert not (folder/(old+'.lnk')).exists()
                assert {p.name for p in folder.iterdir()}=={NAME+'.lnk'}
        seed(old)
        apply();verify()
        print('PASS 4.0.1 renamed Menu and Desktop file targets, arguments and AppUserModelID')
        (root/'same-name').touch()
        seed(NAME)
        desktop=root/'Desk'/(NAME+'.lnk')
        preserved=desktop.read_bytes()
        (root/'no-desktop').touch()
        apply()
        assert desktop.read_bytes()==preserved
        assert (root/'Menu'/(NAME+'.lnk')).read_bytes()!=preserved
        (root/'no-desktop').unlink()
        apply();verify()
        apply();verify()
        print('PASS same-name repair, no-desktop preservation and repeat application')
        print('Excluded WinShell unpin, global notification, real shell folders, launch and registration')
if __name__=='__main__':main()
