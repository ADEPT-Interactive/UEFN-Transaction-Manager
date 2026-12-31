param([string]$Exe,[string]$Snapshot,[string]$Source,[string]$Capture,[int]$ReviewPid)
& "$PSScriptRoot/reopen.ps1" -Exe $Exe -Snapshot $Snapshot -Source $Source -Capture $Capture -ReviewPid $ReviewPid -Editable

