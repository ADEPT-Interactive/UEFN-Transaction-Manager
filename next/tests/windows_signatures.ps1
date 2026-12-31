#requires -Version 7.4
# No installation, certificate imports or signing. Pass the current stamped assembly receipt.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Assembly)
$ErrorActionPreference='Stop'
$next=Split-Path -Parent $PSScriptRoot
$script=Join-Path $next 'bridge/audit_windows.ps1'
$test=Get-Content -LiteralPath $Assembly -Raw|ConvertFrom-Json
if($test.lane -ne 'windows-installed' -or !$test.testOnly -or $test.publicUpdateEnabled){throw 'Expected a private NSIS receipt.'}
$exe=Join-Path (Split-Path -Parent $Assembly) $test.name
$dll=Join-Path $next 'studio/target/release/WebView2Loader.dll'
$loader='86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5'
$publisher='5edd84352db3d8a11accdd6ea17483e07a61162ddecb01611632823a21923027'
$valid=& $script -File $dll -Sha256 $loader -SignerSha256 $publisher
if(!$valid.signerVerified){throw 'Pinned Microsoft loader verification failed.'}
$audit=& $script -File $exe -Sha256 $test.sha256 -InventoryOnly
if($audit.signerVerified -or $audit.signature -ne 'NotSigned'){throw 'Review the test policy.'}
$cases=@(
    @($dll,('0'*64),$publisher,'digest does not match'),
    @($dll,$loader,('0'*64),'Unexpected signing certificate'),
    @($exe,$test.sha256,$publisher,'did not confirm a trusted signature')
)
foreach($case in $cases){
    try{
        $null=& $script -File $case[0] -Sha256 $case[1] -SignerSha256 $case[2]
        throw 'Expected refusal.'
    }catch{if(!$_.Exception.Message.Contains($case[3])){throw}}
}
[ordered]@{trustedRuntime=$valid;privateSetup=$audit;rejected=@('wrong-file','wrong-signer','unsigned-under-signer-policy')}|ConvertTo-Json -Depth 6
