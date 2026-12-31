$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Net.Http
[Console]::InputEncoding=[Text.UTF8Encoding]::new($false);$req=[Console]::In.ReadToEnd() | ConvertFrom-Json
function Assert-Editor {
    $listeners=@(Get-NetTCPConnection -LocalPort 8000 -State Listen -ErrorAction SilentlyContinue)
    if($listeners.Count -ne 1 -or $listeners[0].LocalAddress -ne '127.0.0.1' -or $listeners[0].OwningProcess -ne $req.pid){throw 'Wrong editor listener'}
    $p=Get-CimInstance Win32_Process -Filter ("ProcessId="+[int]$req.pid)
    if($p.CreationDate.ToFileTimeUtc().ToString() -ne $req.birth){throw 'Editor changed'}
}
Assert-Editor
$handler=[Net.Http.HttpClientHandler]::new()
$handler.UseProxy=$false
$handler.AllowAutoRedirect=$false
$client=[Net.Http.HttpClient]::new($handler)
$client.Timeout=[TimeSpan]::FromSeconds(18)
$client.DefaultRequestHeaders.Add('Accept','application/json, text/event-stream')
function Send-EditorRequest($method,$params,$number){
    $body=@{jsonrpc='2.0';method=$method;params=$params}
    if($number){$body.id=$number}
    $content=[Net.Http.StringContent]::new(($body | ConvertTo-Json -Depth 12 -Compress),[Text.Encoding]::UTF8,'application/json')
    $response=$client.PostAsync('http://127.0.0.1:8000/mcp',$content).GetAwaiter().GetResult()
    [void]$response.EnsureSuccessStatusCode()
    if($number -eq 1 -and $response.Headers.Contains('Mcp-Session-Id')){
        $client.DefaultRequestHeaders.Add('Mcp-Session-Id', $response.Headers.GetValues('Mcp-Session-Id'))
    }
    if($number){
        $msg=$response.Content.ReadAsStringAsync().GetAwaiter().GetResult() | ConvertFrom-Json
        if($msg.id -ne $number -or $msg.error -or $msg.result.isError){throw 'Epic MCP rejected operation'}
        return $msg.result
    }
}
[void](Send-EditorRequest 'initialize' @{protocolVersion='2025-11-25';capabilities=@{};clientInfo=@{name='utm';version='5'}} 1)
Send-EditorRequest 'notifications/initialized' @{} 0
$tool=@{toolset_name='editor_toolset.toolsets.python_scripting.PythonScriptingTools';tool_name='execute_python';arguments=@{script=@{language='Python';content=$req.script}}}
$r=Send-EditorRequest 'tools/call' @{name='call_tool';arguments=$tool} 2
[Console]::Write($r.structuredContent.returnValue)

