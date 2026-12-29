import { spawn, type ChildProcess } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import http from 'node:http';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import type { ProjectCandidate } from './contracts.js';
import { projectIsOpen, projectIsOpenAsync } from './projectDiscovery.js';
import { sendUefnConnectorCommand } from './nativeWindows.js';
import { connectorBootstrapCommand } from './connectorBootstrap.js';
import { tryEpicBootstrap, type EpicBootstrapSource } from './epicBootstrap.js';
import { BootstrapPolicy } from './bootstrapPolicy.js';

export type DiagnosticWriter = (message: string) => void;

async function reserveLoopbackPort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const listener = net.createServer();
    listener.once('error', reject);
    listener.listen(0, '127.0.0.1', () => {
      const address = listener.address();
      if (!address || typeof address === 'string') {
        listener.close();
        reject(new Error('Windows did not reserve a loopback port.'));
        return;
      }
      listener.close(error => error ? reject(error) : resolve(address.port));
    });
  });
}

function request(port: number, pathname: string, token?: string, method = 'GET', body?: string, signal?: AbortSignal): Promise<{ status: number; text: string }> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) {
      reject(new Error('Loopback request aborted because the bridge session is stopping.'));
      return;
    }
    let settled = false;
    let req: http.ClientRequest;
    let abort = () => req.destroy(new Error('Loopback request aborted because the bridge session is stopping.'));
    const finish = (callback: () => void) => {
      if (settled) return;
      settled = true;
      signal?.removeEventListener('abort', abort);
      callback();
    };
    req = http.request({
      host: '127.0.0.1', port, path: pathname, method,
      // Windows process-identity validation can briefly exceed the old
      // 1.5-second deadline while UEFN is loading a large project. Keep the
      // bridge fail-closed, but allow the verified local handshake to finish.
      timeout: 5000,
      headers: {
        ...(token ? { 'X-UEM-Token': token } : {}),
        ...(body ? { 'Content-Type': 'application/json', 'Content-Length': Buffer.byteLength(body) } : {}),
      },
    }, response => {
      const chunks: Buffer[] = [];
      response.on('data', chunk => chunks.push(Buffer.from(chunk)));
      response.on('end', () => finish(() => resolve({ status: response.statusCode ?? 0, text: Buffer.concat(chunks).toString('utf8') })));
    });
    req.once('timeout', () => req.destroy(new Error('Loopback request timed out.')));
    req.once('error', error => finish(() => reject(error)));
    signal?.addEventListener('abort', abort, { once: true });
    if (body) req.write(body);
    req.end();
  });
}

async function waitForExit(child: ChildProcess, milliseconds: number): Promise<boolean> {
  if (child.exitCode !== null || child.signalCode !== null) return true;
  return new Promise(resolve => {
    const timer = setTimeout(() => { child.off('exit', exited); resolve(false); }, milliseconds);
    const exited = () => { clearTimeout(timer); resolve(true); };
    child.once('exit', exited);
  });
}

function abortError(): Error {
  return new Error('The bridge session stopped before the operation completed.');
}

function throwIfStopped(stopped: () => boolean): void {
  if (stopped()) throw abortError();
}

function waitWithCancellation(milliseconds: number, signal: AbortSignal, stopped: () => boolean): Promise<void> {
  return new Promise((resolve, reject) => {
    if (signal.aborted || stopped()) {
      reject(abortError());
      return;
    }
    const timer = setTimeout(() => {
      signal.removeEventListener('abort', cancel);
      resolve();
    }, milliseconds);
    const cancel = () => {
      clearTimeout(timer);
      signal.removeEventListener('abort', cancel);
      reject(abortError());
    };
    signal.addEventListener('abort', cancel, { once: true });
  });
}

function writeActiveSession(port: number, editorToken: string, project: ProjectCandidate, connectorScript: string): string {
  // Compatibility: production state remains in the established 4.0.1 user-data
  // namespace. Hidden lifecycle tests can provide an isolated root so a
  // synthetic bridge never overwrites an owner's active session marker.
  const stateRoot = process.env.UEM_TEST_STATE_ROOT
    ? path.resolve(process.env.UEM_TEST_STATE_ROOT)
    : path.join(process.env.LOCALAPPDATA ?? os.tmpdir(), 'UEFN Entitlement Manager');
  fs.mkdirSync(stateRoot, { recursive: true });
  const statePath = path.join(stateRoot, 'active-session.json');
  const temporary = `${statePath}.${process.pid}.${crypto.randomBytes(4).toString('hex')}.tmp`;
  const state = {
    schemaVersion: 1,
    desktopProcessId: process.pid,
    port,
    editorToken,
    contentRoot: project.contentDirectory,
    assetMount: `/${project.assetMount}`,
    projectFile: project.projectFile,
    connectorScript,
  };
  fs.writeFileSync(temporary, `${JSON.stringify(state, null, 2)}\n`, { encoding: 'utf8', flag: 'wx' });
  fs.rmSync(statePath, { force: true });
  fs.renameSync(temporary, statePath);
  return statePath;
}

export class BridgeSession {
  readonly appUrl: string;
  readonly processId: number;
  private stopped = false;
  private readonly requestController = new AbortController();
  private stopPromise: Promise<void> | undefined;
  private lifecycleGeneration = 0;
  private editorBootstrapWatcher: NodeJS.Timeout | undefined;
  private editorBootstrapCheckInFlight = false;
  private editorBootstrapAttemptInFlight = false;
  private editorBootstrapPolicy = new BootstrapPolicy();
  private lastPythonEnabled: boolean | undefined;
  private bootstrapHandshakeConfirmed = false;
  private lastEditorBootstrapWaitDiagnosticAt = 0;
  private bootstrapExhaustionReported = false;

  private constructor(
    private readonly child: ChildProcess,
    private readonly port: number,
    private readonly sessionToken: string,
    private readonly editorToken: string,
    private readonly statePath: string,
    private readonly logPath: string,
    private readonly writeDiagnostic: DiagnosticWriter,
    appUrl: string,
  ) {
    this.appUrl = appUrl;
    this.processId = child.pid ?? 0;
  }

  static async start(appRoot: string, project: ProjectCandidate, writeDiagnostic: DiagnosticWriter, showcaseMode = false): Promise<BridgeSession> {
    const serverPath = path.join(appRoot, 'dist', 'server.cjs');
    if (!fs.existsSync(serverPath)) throw new Error(`The manager bridge build is missing: ${serverPath}`);
    const bootstrapCommand = connectorBootstrapCommand(appRoot);
    const openProject = projectIsOpen(project.projectFile, writeDiagnostic);
    const port = await reserveLoopbackPort();
    const sessionToken = crypto.randomBytes(48).toString('base64url');
    const editorToken = crypto.randomBytes(48).toString('base64url');
    // Compatibility: keep the established per-user log namespace across the rename.
    const logRoot = path.join(process.env.LOCALAPPDATA ?? os.tmpdir(), 'UEFN Entitlement Manager', 'logs');
    fs.mkdirSync(logRoot, { recursive: true });
    const logPath = path.join(logRoot, `bridge-startup-${port}.log`);
    const logHandle = fs.openSync(logPath, 'a');
    const environment = {
      ...process.env,
      ELECTRON_RUN_AS_NODE: '1',
      PORT: String(port),
      UEM_SESSION_TOKEN: sessionToken,
      UEM_EDITOR_TOKEN: editorToken,
      UEM_CONTENT_ROOT: project.contentDirectory,
      UEM_ASSET_MOUNT: `/${project.assetMount}`,
      UEM_PROJECT_FILE: project.projectFile,
      UEM_PROJECT_PYTHON_ENABLED: project.pythonEnabled ? '1' : '0',
      UEM_AUTO_CONNECTOR_INSTALLED: bootstrapCommand ? '1' : '0',
      UEM_UEFN_PROCESS_ID: String(openProject?.processId ?? 0),
      UEM_IDLE_TIMEOUT_MS: '120000',
    };
    const child = spawn(process.execPath, [serverPath], {
      cwd: appRoot,
      env: environment,
      windowsHide: true,
      detached: false,
      stdio: ['ignore', logHandle, logHandle],
    });
    fs.closeSync(logHandle);
    let statePath = '';
    try {
      let healthy = false;
      // Cold Electron launches can take more than ten seconds while UEFN
      // is loading. Bound the whole handshake, including pending requests.
      const startup = AbortSignal.timeout(30_000);
      while (!startup.aborted && child.exitCode === null && child.signalCode === null) {
        try {
          const response = await request(port, '/api/health', undefined, 'GET', undefined, startup);
          if (response.status === 200 && response.text.includes('UEFN Entitlement Manager Bridge')) {
            healthy = true;
            break;
          }
        } catch {
          // The bridge may not have bound the port yet.
        }
        await new Promise(resolve => setTimeout(resolve, 250));
      }
      if (!healthy) {
        const output = fs.existsSync(logPath) ? fs.readFileSync(logPath, 'utf8').slice(-6000) : 'Bridge log unavailable.';
        const reason = startup.aborted ? 'No verified response within 30 seconds.' : `Process exited (${child.signalCode ?? child.exitCode}).`;
        throw new Error(`The secure project bridge did not start. ${reason}\n\n${output}`);
      }
      const fragment = new URLSearchParams({
        token: sessionToken,
        contentDir: project.contentDirectory,
        assetFolder: 'EntitlementIcons',
        verseFile: 'managed_transactions.verse',
        pythonEnabled: String(project.pythonEnabled),
        projectFile: project.projectFile,
        ...(showcaseMode ? { showcase: '1' } : {}),
      });
      const connectorScript = path.join(appRoot, 'entitlement_manager.py');
      statePath = writeActiveSession(port, editorToken, project, connectorScript);
      const session = new BridgeSession(child, port, sessionToken, editorToken, statePath, logPath, writeDiagnostic, `http://127.0.0.1:${port}/#${fragment}`);
      writeDiagnostic(`Bridge started: pid=${child.pid ?? 0}, port=${port}, project=${path.basename(project.projectFile)}`);
      if (bootstrapCommand) session.watchForEditorBootstrap(project.projectFile, bootstrapCommand, { scriptPath: path.join(appRoot, 'uefn_auto_connector.py'), contentRoot: project.contentDirectory, assetMount: project.assetMount }, openProject?.windowTitle);
      return session;
    } catch (error) {
      if (statePath) fs.rmSync(statePath, { force: true });
      if (child.exitCode === null) child.kill();
      throw error;
    }
  }

  private isCurrent(generation = this.lifecycleGeneration): boolean {
    return !this.stopped && generation === this.lifecycleGeneration;
  }

  async retryEditorConnection(): Promise<{ success: boolean; error?: string }> {
    if (this.stopped) return { success: false, error: 'This project session has closed.' };
    if (this.editorBootstrapAttemptInFlight) return { success: false, error: 'Connection attachment is already in progress. Try again shortly.' };
    if (!this.editorBootstrapWatcher) return { success: false, error: 'The application connector is missing. Reinstall this UTM build.' };
    this.editorBootstrapPolicy.reset();
    this.bootstrapExhaustionReported = false;
    this.lastEditorBootstrapWaitDiagnosticAt = 0;
    this.bootstrapHandshakeConfirmed = false;
    await request(this.port, '/api/editor/bootstrap-status', this.sessionToken, 'POST', JSON.stringify({ state: 'waiting', message: 'Connection retry requested. Waiting for the linked project and Python scripting.' }), this.requestController.signal);
    this.writeDiagnostic('Editor connection retry requested for the current project session.');
    return { success: true };
  }

  private watchForEditorBootstrap(projectFile: string, bootstrapCommand: string, bootstrapSource: EpicBootstrapSource, initialWindowTitle?: string): void {
    const check = async () => {
      const generation = this.lifecycleGeneration;
      if (!this.isCurrent(generation) || this.editorBootstrapCheckInFlight || this.editorBootstrapAttemptInFlight) return;
      this.editorBootstrapCheckInFlight = true;
      try {
        const status = await request(this.port, '/api/editor/status', this.sessionToken, 'GET', undefined, this.requestController.signal);
        if (!this.isCurrent(generation)) return;
        let statusBody: { editorConnected?: boolean; connectorAlive?: boolean; pythonEnabled?: boolean; readinessReason?: string } = {};
        try { statusBody = JSON.parse(status.text) as typeof statusBody; } catch { /* the status endpoint is retried below */ }

        const pythonEnabled = statusBody.pythonEnabled === true;
        if (this.lastPythonEnabled !== undefined && this.lastPythonEnabled !== pythonEnabled) {
          this.editorBootstrapPolicy.reset();
          this.bootstrapExhaustionReported = false;
          this.bootstrapHandshakeConfirmed = false;
          this.writeDiagnostic(`Automatic UEFN connector bootstrap eligibility changed: pythonEnabled=${pythonEnabled}.`);
        }
        this.lastPythonEnabled = pythonEnabled;
        if (!pythonEnabled) return;

        if (status.status === 200 && statusBody.editorConnected) {
          this.bootstrapExhaustionReported = false;
          const decision = this.editorBootstrapPolicy.observe({ now: Date.now(), connectorAlive: Boolean(statusBody.connectorAlive), editorConnected: true });
          if (!this.bootstrapHandshakeConfirmed) {
            this.bootstrapHandshakeConfirmed = true;
            this.writeDiagnostic(`Automatic UEFN connector handshake confirmed for ${decision.identity ?? 'the linked project'}.`);
          }
          return;
        }
        this.bootstrapHandshakeConfirmed = false;
        const openProject = await projectIsOpenAsync(projectFile, this.writeDiagnostic);
        if (!this.isCurrent(generation)) return;
        const decision = this.editorBootstrapPolicy.observe({ now: Date.now(), project: openProject ? { projectFile, processId: openProject.processId } : undefined, connectorAlive: Boolean(statusBody.connectorAlive), editorConnected: false });
        if (decision.identityCleared) {
          this.writeDiagnostic('Automatic UEFN connector bootstrap identity cleared because the linked project is no longer open.');
        }
        if (!openProject) {
          const now = Date.now();
          if (now - this.lastEditorBootstrapWaitDiagnosticAt >= 5000) {
            this.lastEditorBootstrapWaitDiagnosticAt = now;
            this.writeDiagnostic('Automatic UEFN connector is waiting for the linked project to finish opening.');
          }
          return;
        }
        if (decision.identityChanged) {
          this.bootstrapExhaustionReported = false;
          this.writeDiagnostic(`Automatic UEFN connector bootstrap tracking linked project identity: project=${projectFile}, pid=${openProject.processId}, graceMs=4000.`);
        }
        if (decision.kind === 'waiting') {
          const now = Date.now();
          if (now - this.lastEditorBootstrapWaitDiagnosticAt >= 5000) {
            this.lastEditorBootstrapWaitDiagnosticAt = now;
            this.writeDiagnostic(`Automatic UEFN connector bootstrap is waiting: reason=${decision.reason}, project=${projectFile}, pid=${openProject.processId}${statusBody.readinessReason ? `, readiness=${statusBody.readinessReason}` : ''}.`);
          }
          return;
        }
        if (decision.kind === 'exhausted') {
          if (this.bootstrapExhaustionReported) return;
          this.bootstrapExhaustionReported = true;
          const message = `UEFN did not confirm the connector handshake after ${decision.maxAttempts} supported automatic command attempts for pid=${openProject.processId}. UTM keeps retrying through focus-free attachment only; select Retry connection to let it send the connector command to the UEFN window again.`;
          this.writeDiagnostic(`Automatic UEFN connector bootstrap exhausted: ${message}`);
          await request(this.port, '/api/editor/bootstrap-status', this.sessionToken, 'POST', JSON.stringify({ state: 'failed', message, attemptNumber: decision.attemptNumber, intendedProject: projectFile, uefnProcessId: openProject.processId, method: 'uefn-python-console' }), this.requestController.signal);
          return;
        }
        if (decision.kind !== 'attempt' || !this.isCurrent(generation)) return;
        this.bootstrapExhaustionReported = false;
        this.writeDiagnostic(`Automatic UEFN connector found the linked project: project=${projectFile}, pid=${openProject.processId}; bootstrap attempt ${decision.attemptNumber}/${decision.maxAttempts}, reason=${decision.reason}, nextRetryAt=${new Date(decision.nextRetryAt).toISOString()}.`);
        this.editorBootstrapAttemptInFlight = true;
        await this.bootstrapOpenEditor(openProject.windowTitle ?? initialWindowTitle, projectFile, openProject.processId, decision.attemptNumber, generation, bootstrapCommand, bootstrapSource, decision.allowForegroundInput);
      } catch (error) {
        if (this.isCurrent(generation)) this.writeDiagnostic(`Automatic UEFN connector readiness check did not complete: ${error instanceof Error ? error.message : String(error)}`);
      } finally {
        this.editorBootstrapCheckInFlight = false;
        this.editorBootstrapAttemptInFlight = false;
      }
    };

    // The editor can be launched after UTM. Poll for the exact configured project
    // so startup ordering does not strand a valid session in the disconnected state.
    this.editorBootstrapWatcher = setInterval(() => void check(), 1000);
    this.editorBootstrapWatcher.unref?.();
    void check();
  }

  private async bootstrapOpenEditor(windowTitle: string | undefined, intendedProject: string, uefnProcessId: number, attemptNumber: number, generation: number, command: string, bootstrapSource: EpicBootstrapSource, allowForegroundInput = true) {
    let method = 'epic-mcp';
    try {
      for (let attempt = 0; attempt < 8; attempt += 1) {
        throwIfStopped(() => !this.isCurrent(generation));
        const status = await request(this.port, '/api/editor/status', this.sessionToken, 'GET', undefined, this.requestController.signal);
        throwIfStopped(() => !this.isCurrent(generation));
        if (/"editorConnected"\s*:\s*true/i.test(status.text)) return;
        await waitWithCancellation(500, this.requestController.signal, () => !this.isCurrent(generation));
      }
      throwIfStopped(() => !this.isCurrent(generation));
      await request(this.port, '/api/editor/bootstrap-status', this.sessionToken, 'POST', JSON.stringify({ state: 'attempting', message: `Attaching the application connector to UEFN pid=${uefnProcessId}.`, attemptNumber, intendedProject, uefnProcessId, method }), this.requestController.signal);
      throwIfStopped(() => !this.isCurrent(generation));
      const mcpPort = Number(process.env.UTM_EPIC_MCP_PORT ?? 8000);
      let sent = Number.isInteger(mcpPort) && mcpPort > 0 && mcpPort <= 65535 &&
        await tryEpicBootstrap(bootstrapSource, uefnProcessId, this.requestController.signal, mcpPort);
      throwIfStopped(() => !this.isCurrent(generation));
      if (!sent && !allowForegroundInput) {
        // Recovery cycles after the first budget stay focus-free: never
        // repeatedly bring UEFN to the foreground and type into it unattended.
        this.writeDiagnostic(`Automatic UEFN connector recovery attempt ${attemptNumber} skipped foreground input; focus-free attachment was unavailable. Retry connection re-enables it.`);
        await request(this.port, '/api/editor/bootstrap-status', this.sessionToken, 'POST', JSON.stringify({ state: 'failed', message: 'Focus-free attachment is unavailable. Select Retry connection to send the connector command to the UEFN window.', attemptNumber, intendedProject, uefnProcessId, method, commandAccepted: false }), this.requestController.signal);
        return;
      }
      if (!sent) {
        // Current UEFN exposes Python/Python REPL in this input bar. Prefer
        // its verified Python form; retain the console form on the second
        // bounded attempt for editors that expose a command-console mode.
        const inputMode = attemptNumber === 2 ? 'console' : 'python';
        method = `uefn-${inputMode}-input`;
        const modeCommand = connectorBootstrapCommand(path.dirname(bootstrapSource.scriptPath), inputMode) ?? command;
        sent = await sendUefnConnectorCommand(windowTitle, modeCommand, this.requestController.signal, uefnProcessId);
      }
      throwIfStopped(() => !this.isCurrent(generation));
      if (!sent) {
        const message = `The verified UEFN window could not accept the supported automatic connector command for pid=${uefnProcessId}.`;
        this.writeDiagnostic(`Automatic UEFN connector bootstrap attempt ${attemptNumber} failed before command delivery: ${message}`);
        await request(this.port, '/api/editor/bootstrap-status', this.sessionToken, 'POST', JSON.stringify({ state: 'failed', message, attemptNumber, intendedProject, uefnProcessId, method, commandAccepted: false }), this.requestController.signal);
        return;
      }
      this.writeDiagnostic(`Automatic UEFN connector bootstrap command delivered: attempt=${attemptNumber}, project=${intendedProject}, pid=${uefnProcessId}, method=${method}.`);
      for (let attempt = 0; attempt < 16; attempt += 1) {
        await waitWithCancellation(500, this.requestController.signal, () => !this.isCurrent(generation));
        const status = await request(this.port, '/api/editor/status', this.sessionToken, 'GET', undefined, this.requestController.signal);
        throwIfStopped(() => !this.isCurrent(generation));
        if (status.status === 200 && /"editorConnected"\s*:\s*true/i.test(status.text)) {
          this.writeDiagnostic(`Automatic UEFN connector bootstrap handshake confirmed: attempt=${attemptNumber}, project=${intendedProject}, pid=${uefnProcessId}.`);
          await request(this.port, '/api/editor/bootstrap-status', this.sessionToken, 'POST', JSON.stringify({ state: 'connected', message: 'Application connector attachment produced a verified handshake.', attemptNumber, intendedProject, uefnProcessId, method, commandAccepted: true, handshakeConfirmed: true }), this.requestController.signal);
          return;
        }
        if (status.status === 200 && /"connectorAlive"\s*:\s*true/i.test(status.text)) {
          const message = 'The connector heartbeat is alive; UTM is waiting for the verified project-readiness assertion.';
          this.writeDiagnostic(`Automatic UEFN connector bootstrap command accepted without immediate readiness: attempt=${attemptNumber}, project=${intendedProject}, pid=${uefnProcessId}.`);
          await request(this.port, '/api/editor/bootstrap-status', this.sessionToken, 'POST', JSON.stringify({ state: 'waiting', message, attemptNumber, intendedProject, uefnProcessId, method, commandAccepted: true, handshakeConfirmed: false }), this.requestController.signal);
          return;
        }
      }
      const message = `UEFN did not confirm the connector handshake after supported command attempt ${attemptNumber}.`;
      this.writeDiagnostic(`Automatic UEFN connector bootstrap attempt ${attemptNumber} failed after command delivery: ${message}`);
      await request(this.port, '/api/editor/bootstrap-status', this.sessionToken, 'POST', JSON.stringify({ state: 'failed', message, attemptNumber, intendedProject, uefnProcessId, method, commandAccepted: true, handshakeConfirmed: false }), this.requestController.signal);
    } catch (error) {
      if (this.isCurrent(generation)) this.writeDiagnostic(`Automatic UEFN connector bootstrap did not complete: ${error instanceof Error ? error.message : String(error)}`);
    }
  }

  async stop(): Promise<void> {
    if (this.stopPromise) return this.stopPromise;
    this.stopped = true;
    this.lifecycleGeneration += 1;
    this.requestController.abort();
    if (this.editorBootstrapWatcher) clearInterval(this.editorBootstrapWatcher);
    this.editorBootstrapWatcher = undefined;
    this.stopPromise = this.stopInternal();
    return this.stopPromise;
  }

  private async stopInternal(): Promise<void> {
    const startedAt = Date.now();
    this.writeDiagnostic(`Bridge shutdown started: pid=${this.processId}, port=${this.port}`);
    try {
      if (this.child.exitCode === null) {
        try {
          // Abort readiness/bootstrap work first. Shutdown itself gets one
          // independent request so the bridge can release its leases before
          // the bounded process wait.
          const response = await request(this.port, '/api/session/shutdown', this.sessionToken, 'POST');
          this.writeDiagnostic(`Bridge shutdown response: ${response.status}`);
        } catch (error) {
          this.writeDiagnostic(`Bridge shutdown request failed: ${error instanceof Error ? error.message : String(error)}`);
        }
        if (!await waitForExit(this.child, 3000)) {
          this.child.kill();
          await waitForExit(this.child, 1500);
        }
      }
    } finally {
      try {
        if (fs.existsSync(this.statePath)) {
          const current = fs.readFileSync(this.statePath, 'utf8');
          if (current.includes(`"editorToken": "${this.editorToken}"`)) fs.rmSync(this.statePath, { force: true });
        }
      } catch (error) {
        this.writeDiagnostic(`Editor connector session cleanup failed: ${error instanceof Error ? error.message : String(error)}`);
      }
      this.writeDiagnostic(`Bridge shutdown completed: pid=${this.processId}, port=${this.port}, durationMs=${Date.now() - startedAt}, log=${this.logPath}`);
    }
  }
}
