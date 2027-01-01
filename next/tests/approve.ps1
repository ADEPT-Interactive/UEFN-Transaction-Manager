param([int]$TestProcess,[string]$Directory,[string]$Revision)
$ErrorActionPreference='Stop'
$p=Get-Process -Id $TestProcess
if ($p.ProcessName -ne 'utm-desktop' -or !(Split-Path $Directory -Leaf).StartsWith('utm-shared-') -or (Split-Path $Directory) -ne $env:TEMP) {throw "Not the test application"}
if (!(Get-CimInstance Win32_Process -Filter "ProcessId=$TestProcess").CommandLine.Contains("$Directory\Aurora.uefnproject")) {throw "Wrong project"}
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type 'using System; using System.Runtime.InteropServices; public class Review{[DllImport("user32")] public static extern IntPtr GetDlgItem(IntPtr w,int id); [DllImport("user32")] public static extern bool PostMessage(IntPtr w,int m,int a,int b);}'
$h=$p.MainWindowHandle
if($h -eq [IntPtr]::Zero){throw 'No visible test window'}
$window=[System.Windows.Automation.AutomationElement]::FromHandle($h)
[void][Review]::PostMessage([Review]::GetDlgItem($h,125),245,0,0)
Start-Sleep -Milliseconds 300
$nodes=$window.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
$dialog=$nodes[0].Current
if($dialog.Name -ne 'Approve agent save' -or $dialog.ClassName -ne '#32770' -or $dialog.ProcessId -ne $TestProcess -or !$nodes[3].Current.Name.Contains($Directory) -or !$nodes[3].Current.Name.Contains($Revision)){throw 'Incorrect approval context'}
[void][Review]::PostMessage([Review]::GetDlgItem([intptr]$dialog.NativeWindowHandle,6),245,0,0)
Start-Sleep -Milliseconds 150
