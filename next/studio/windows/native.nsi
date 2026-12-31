; Private, x64 Rust application. No registry, shell folders, network, elevation or automatic startup.
; The executable lives next to the disposable profile and requires an explicit operation.
Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 8
SetDatablockOptimize on
ManifestDPIAware true
Name "UEFN Transaction Manager 5"
OutFile "UTM-5-Private-Setup.exe"
Icon "utm.ico"
BrandingText "UEFN Transaction Manager   /   Private review"
VIProductVersion "5.0.0.0"
VIAddVersionKey "ProductName" "UEFN Transaction Manager"
VIAddVersionKey "FileDescription" "UTM 5 native setup for a disposable profile"
VIAddVersionKey "LegalCopyright" "ADEPT Interactive"
VIAddVersionKey "FileVersion" "${BUILD}"
VIAddVersionKey "ProductVersion" "${BUILD}"
!include "FileFunc.nsh"
!include "x64.nsh"
Page instfiles
ShowInstDetails show
Var ProfileRoot
Var Operation

Function .onInit
  ${IfNot} ${RunningX64}
    SetErrorLevel 24
    Quit
  ${EndIf}
  StrCpy $ProfileRoot "$EXEDIR\UTM-Private-Profile"
  ${GetParameters} $0
  ${GetOptions} $0 "/UTM=" $Operation
  StrCmp $Operation "install" guard
  StrCmp $Operation "verify" guard
  StrCmp $Operation "remove" guard refuse
guard:
  IfFileExists "$ProfileRoot\DISPOSABLE-UTM-TEST" 0 refuse
  IfFileExists "$ProfileRoot\Menu\*.*" 0 refuse
  IfFileExists "$ProfileRoot\Programs\*.*" 0 refuse
  Return
refuse:
  MessageBox MB_OK|MB_ICONEXCLAMATION "This private setup requires a disposable UTM test profile and an explicit operation." /SD IDOK
  SetErrorLevel 23
  Quit
FunctionEnd

Section
  InitPluginsDir
  SetOutPath "$PLUGINSDIR\native"
  SetOverwrite off
  ClearErrors
  File /r "payload\*.*"
  IfErrors failed
  SetOutPath "$ProfileRoot"
  StrCmp $Operation "install" 0 run
  ClearErrors
  CreateShortCut "$PLUGINSDIR\menu.lnk" "$ProfileRoot\Programs\UEFN Transaction Manager 5\native\utm-desktop.exe" "" "$ProfileRoot\Programs\UEFN Transaction Manager 5\native\utm-desktop.exe" 0 SW_SHOWNORMAL "" "UEFN Transaction Manager 5"
  IfErrors failed
run:
  DetailPrint "Checking the native application against the reviewed manifest…"
  nsExec::ExecToStack /TIMEOUT=90000 '"$PLUGINSDIR\native\utm.exe" private-setup "$Operation" "$ProfileRoot" "$PLUGINSDIR\native\UTM-RELEASE.json" "${PIN}" --confirm'
  Pop $0
  Pop $1
  DetailPrint "$1"
  StrCmp $0 "0" done failed
failed:
  SetErrorLevel 29
  Abort "UTM could not complete this operation. Keep the existing application and recovery data."
done:
  DetailPrint "Verified private profile."
  SetErrorLevel 0
SectionEnd
