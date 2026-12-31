#requires -Version 7.4
# Read-only. Validate independent pins without executing the file. Inventory
# mode describes the policy of a historic file and never approves a signer.
[CmdletBinding(DefaultParameterSetName='Verify')]
param(
    [Parameter(Mandatory)][string]$File,
    [Parameter(Mandatory)][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$Sha256,
    [Parameter(Mandatory,ParameterSetName='Verify')][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$SignerSha256,
    [Parameter(Mandatory,ParameterSetName='Inventory')][switch]$InventoryOnly
)
$ErrorActionPreference='Stop'
if(!$IsWindows){throw 'Windows certificate validation is required.'}
$path=(Microsoft.PowerShell.Management\Get-Item -LiteralPath $File -Force)
if($path -isnot [IO.FileInfo] -or $path.Extension -notin '.exe','.dll' -or $path.FullName -notmatch '^[a-z]:\\[^:]+$'){
    throw 'Choose a local Windows executable or library.'
}
for($node=$path;$node;$node=if($node -is [IO.FileInfo]){$node.Directory}else{$node.Parent}){
    if($node.Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Review a physical copy outside redirected folders.'}
}
$stream=[IO.File]::Open($path.FullName,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
try {
    $actual=[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)).ToLowerInvariant()
    if($actual -cne $Sha256.ToLowerInvariant()){throw 'The reviewed file digest does not match.'}
    $signature=Microsoft.PowerShell.Security\Get-AuthenticodeSignature -LiteralPath $path.FullName
    if(!$signature -or $signature.Path -ine $path.FullName){throw 'No matching Windows verification result.'}
    $status=$signature.Status.ToString()
    $certificate=if($signature.SignerCertificate){
        [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($signature.SignerCertificate.RawData)).ToLowerInvariant()
    }
    if(!$InventoryOnly){
        if($status -ne 'Valid' -or !$certificate){throw "Windows did not confirm a trusted signature ($status)."}
        if($certificate -cne $SignerSha256.ToLowerInvariant()){throw 'Unexpected signing certificate.'}
    }
    [pscustomobject]@{
        name=$path.Name
        bytes=$stream.Length
        sha256=$actual
        signature=$status
        certificateSha256=$certificate
        signerVerified=![bool]$InventoryOnly
    }
} finally {
    $stream.Dispose()
}
