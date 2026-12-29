import path from 'node:path';

export interface EpicBootstrapSource {
  scriptPath: string;
  contentRoot: string;
  assetMount: string;
}

/** Optional attachment through Epic's local Unreal MCP. The bridge still
 * requires a separate authenticated heartbeat from the selected editor. */
export async function tryEpicBootstrap(source: EpicBootstrapSource, processId: number, signal?: AbortSignal, port = 8000): Promise<boolean> {
  if (!Number.isSafeInteger(processId) || processId <= 0) return false;
  const requestSignal = AbortSignal.any([AbortSignal.timeout(5000), ...(signal ? [signal] : [])]);
  const headers = new Headers({ 'Content-Type': 'application/json', Accept: 'application/json, text/event-stream' });
  const post = async (method: string, params?: unknown, id?: number) => {
    const response = await fetch(`http://127.0.0.1:${port}/mcp`, {
      method: 'POST', signal: requestSignal, redirect: 'error', headers,
      body: JSON.stringify({ jsonrpc: '2.0', id, method, params }),
    });
    if (!response.ok) throw new Error('Epic MCP unavailable');
    const session = response.headers.get('Mcp-Session-Id');
    if (method === 'initialize' && session) headers.set('Mcp-Session-Id', session);
    if (id === undefined) { await response.body?.cancel(); return; }
    const reply = await response.json();
    if (reply.id !== id || reply.error || !reply.result || reply.result.isError) throw new Error('Epic MCP request failed');
    return reply.result;
  };
  try {
    await post('initialize', { protocolVersion: '2025-11-25', capabilities: {}, clientInfo: { name: 'utm', version: '1' } }, 1);
    await post('notifications/initialized');
    const literal = (value: string) => JSON.stringify(value.replaceAll('\\', '/'));
    const mount = literal(source.assetMount.replace(/^\/+|\/+$/g, ''));
    const content = [
      'import os, runpy, unreal',
      'def utm_attach():',
      `    if os.getpid() != ${processId}: return False`,
      `    if str(unreal.EditorAssetLibrary.get_project_root_asset_directory()).strip('/').casefold() != ${mount}.casefold(): return False`,
      `    root = unreal.PluginBlueprintLibrary.get_plugin_content_dir(${mount})`,
      `    if not root or not os.path.samefile(root, ${literal(path.resolve(source.contentRoot))}): return False`,
      `    return runpy.run_path(${literal(path.resolve(source.scriptPath))}, run_name='utm_connector_bootstrap')['install']()`,
      "'utm-attached' if utm_attach() else 'utm-mismatch'",
    ].join('\n');
    const result = await post('tools/call', { name: 'call_tool', arguments: {
      toolset_name: 'editor_toolset.toolsets.python_scripting.PythonScriptingTools',
      tool_name: 'execute_python', arguments: { script: { content, language: 'Python' } },
    } }, 2);
    return result.structuredContent?.returnValue === 'utm-attached';
  } catch {
    return false;
  }
}
