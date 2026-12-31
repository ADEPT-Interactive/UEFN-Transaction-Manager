// Test-only transport. Exercise the locked NsisUpdater with a Node HTTP adapter.
// No Electron app, current user profile, child processes, installer or native modules.
'use strict';
const assert = require('node:assert/strict');
const { createRequire } = require('node:module');
const { readFileSync } = require('node:fs');
const path = require('node:path');

const [sdk, baseline, version, expected] = process.argv.slice(2);
const root = process.cwd();
const config = path.join(root, 'app-update.yml');
const local = createRequire(path.join(sdk, 'package.json'));
const { NsisUpdater } = local('electron-updater/out/NsisUpdater');
const { ElectronHttpExecutor } = local('electron-updater/out/electronHttpExecutor');
const http = require('node:http');
const { load } = createRequire(local.resolve('electron-updater'))('js-yaml');
const feed = load(readFileSync(config, 'utf8'));
const url = new URL(feed.url);
assert.equal(url.protocol, 'http:');
assert.equal(url.hostname, '127.0.0.1');
assert.match(url.pathname, /^\/[0-9a-f]{36}\/$/);
assert.equal(feed.provider, 'generic');
assert.equal(feed.updaterCacheDirName, 'uefn-entitlement-manager-updater');
const rejection = expected === 'publisher-refusal';
const refusalName = 'UTM inert refusal fixture';
assert.equal(feed.publisherName, rejection ? refusalName : undefined);
assert.equal(process.permission.has('child'), false);
assert.equal(process.permission.has('addons'), false);
assert.equal(process.permission.has('fs.write', sdk), false);
const pending = path.join(root, feed.updaterCacheDirName, 'pending');
class LocalOnly extends ElectronHttpExecutor {
  createRequest(opts, callback) {
    assert.equal(opts.protocol, 'http:');
    assert.equal(opts.hostname, url.hostname);
    assert.equal(String(opts.port), url.port);
    assert.ok(opts.path.startsWith(url.pathname));
    return http.request(opts, callback);
  }
}

async function run() {
  const denied = () => { throw new Error('Unexpected installation action'); };
  const app = { version: baseline, isPackaged: true, name: 'UEFN Transaction Manager',
    appUpdateConfigPath: config, baseCachePath: root, userDataPath: path.join(root, 'user'),
    whenReady: async () => {}, onQuit: denied, quit: denied, relaunch: denied };
  const updater = new NsisUpdater(null, app);
  updater.autoDownload = false;
  updater.autoInstallOnAppQuit = false;
  updater.logger = null;
  updater.httpExecutor = new LocalOnly();
  let refusals = 0;
  if (rejection) {
    // Separate negative test configuration only. This callback has no success
    // path and makes no assertion about operating-system signature validation.
    updater.verifyUpdateCodeSignature = async (required, file) => {
      assert.deepEqual(required, [refusalName]);
      assert.equal(path.dirname(file), pending);
      assert.deepEqual(readFileSync(file), Buffer.from('Test bytes. This is not an executable.\n'.repeat(17)));
      refusals++;
      return 'Inert fixture rejected';
    };
  }
  const status = await updater.checkForUpdates();
  assert.equal(status?.isUpdateAvailable, true);
  assert.equal(status.updateInfo.version, version);
  const events = [];
  updater.on('update-downloaded', e => events.push(e.version));
  try {
    const files = await updater.downloadUpdate();
    assert.equal(expected, 'ready');
    assert.equal(files.length, 1);
    assert.equal(path.dirname(files[0]), pending);
    assert.deepEqual(events, [version]);
  } catch (error) {
    if (rejection) {
      assert.equal(error.code, 'ERR_UPDATER_INVALID_SIGNATURE');
      assert.ok(error.message.includes('Inert fixture rejected'));
    } else if (expected !== 'damaged' || error.code !== 'ERR_CHECKSUM_MISMATCH') throw error;
    assert.deepEqual(events, []);
  }
  assert.equal(refusals, rejection ? 1 : 0);
  process.stdout.write(JSON.stringify({result: expected, events: events.length,
    ...(rejection ? {refusals} : {}),
    updater: local('electron-updater/package.json').version}));
}

run().catch(error => {
  // Never log the random feed URL, HTTP headers, absolute paths or the profile.
  const at = error.stack?.split('\n').find(line => line.includes('updater-client.cjs:'));
  const line = at?.match(/updater-client\.cjs:(\d+)/)?.[1];
  const frame = error.stack?.match(/[\\/]([\w-]+\.js:\d+):\d+/)?.[1];
  console.error(JSON.stringify({reason: error.code ?? error.name, line, frame}));
  process.exitCode = 1;
});
