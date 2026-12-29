import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { isNewCreationRequest } from '../src/services/creationIntent';
import { readActiveProjectFromCurrentLog } from '../electron/projectDiscovery';

const root = path.resolve(import.meta.dirname, '..');
const read = (relativePath: string) => fs.readFileSync(path.join(root, relativePath), 'utf8');

test('UEFN discovery accepts normal post-open project-browser selection but stays fail-closed without an open record', () => {
  const previousLocalAppData = process.env.LOCALAPPDATA;
  const localAppData = fs.mkdtempSync(path.join(os.tmpdir(), 'uem-project-discovery-'));
  const logDirectory = path.join(localAppData, 'UnrealEditorFortnite', 'Saved', 'Logs');
  fs.mkdirSync(logDirectory, { recursive: true });
  const projectFile = path.join(localAppData, 'TaB', 'TaB.uefnproject').replaceAll('\\', '/');
  const logPath = path.join(logDirectory, 'UnrealEditorFortnite.log');
  try {
    process.env.LOCALAPPDATA = localAppData;
    fs.writeFileSync(logPath, `Successfully opened project '${projectFile}'\nLogValkyrieProjectBrowser: Selected Project (Direct): {}`);
    assert.equal(readActiveProjectFromCurrentLog(), projectFile);
    fs.appendFileSync(logPath, '\n' + 'x'.repeat(10 * 1024 * 1024));
    assert.equal(readActiveProjectFromCurrentLog(), projectFile);
    fs.appendFileSync(logPath, '\nCurrent project was closed');
    assert.equal(readActiveProjectFromCurrentLog(), null);
    fs.writeFileSync(logPath, 'LogValkyrieProjectBrowser: Selected Project (Direct): {}');
    assert.equal(readActiveProjectFromCurrentLog(), null);
  } finally {
    if (previousLocalAppData === undefined) delete process.env.LOCALAPPDATA;
    else process.env.LOCALAPPDATA = previousLocalAppData;
    fs.rmSync(localAppData, { recursive: true, force: true });
  }
});

test('interactive confirmations are app-rendered rather than browser-native', () => {
  const componentSources = fs.readdirSync(path.join(root, 'src', 'components'))
    .filter(fileName => fileName.endsWith('.tsx'))
    .map(fileName => read(path.join('src', 'components', fileName)))
    .join('\n');
  const appSource = read(path.join('src', 'App.tsx'));
  assert.doesNotMatch(`${appSource}\n${componentSources}`, /window\.(?:alert|confirm|prompt)\s*\(/);
  assert.match(componentSources, /role="alertdialog"/);
});

test('the supplied V-Bucks icon is bundled and rendered as a colorable mask', () => {
  const iconPath = path.join(root, 'public', 'vbucks-icon.png');
  assert.ok(fs.statSync(iconPath).size > 0);
  assert.ok(fs.statSync(iconPath).size < 20_000);
  assert.match(read(path.join('src', 'components', 'VBucksIcon.tsx')), /maskImage: 'url\(\/vbucks-icon\.png\)'/);
});

test('Verse API is globally available and desktop chrome is app-rendered', () => {
  const appSource = read(path.join('src', 'App.tsx'));
  const verseSource = read(path.join('src', 'components', 'VersePreview.tsx'));
  const titleBarSource = read(path.join('src', 'components', 'DesktopTitleBar.tsx'));
  const desktopSource = read(path.join('electron', 'main.ts'));
  assert.match(appSource, />Verse API<\/button>/);
  assert.doesNotMatch(verseSource, /Beginner setup/i);
  assert.doesNotMatch(titleBarSource, /uem-mark\.svg|UEFN Entitlement Manager/);
  assert.match(titleBarSource, /text-rose-400/);
  assert.match(desktopSource, /frame:\s*false/);
  assert.match(desktopSource, /uem:window:action/);
  assert.match(desktopSource, /new BrowserWindow/);
  assert.match(desktopSource, /setAppUserModelId/);
  assert.match(desktopSource, /icon:\s*iconPath/);
});

test('creator guidance and template chooser stay streamlined', () => {
  const appSource = read(path.join('src', 'App.tsx'));
  const setupSource = read(path.join('src', 'components', 'SetupPanel.tsx'));
  const chooserSource = read(path.join('src', 'components', 'EntitlementList.tsx'));
  const userFacingPythonCopy = [appSource, setupSource, read('README.md'), read('README-USER.txt'), read(path.join('server', 'index.ts')), read(path.join('electron', 'launcher.html'))].join('\n');
  assert.doesNotMatch(userFacingPythonCopy, /restart UEFN/i);
  assert.match(setupSource, /Python Editor Scripting/);
  assert.match(setupSource, /Beta Access/);
  assert.doesNotMatch(setupSource, /Reward handling|legacy-named/);
  assert.doesNotMatch(chooserSource, /Starting price/);
  assert.match(chooserSource, /aria-expanded=\{selected\}/);
  assert.match(chooserSource, /whitespace-nowrap/);
  assert.match(chooserSource, /Use this template/);
});

test('offer creation is an explicit one-shot intent and cannot be replayed by workspace remounts', () => {
  const chooserSource = read(path.join('src', 'components', 'EntitlementList.tsx'));
  const appSource = read(path.join('src', 'App.tsx'));
  let lastConsumedRequest = 0;

  // Case 1 / 3: an explicit new-entitlement request opens once, then the
  // same request is inert after the chooser/editor flow closes.
  assert.equal(isNewCreationRequest(1, lastConsumedRequest), true);
  lastConsumedRequest = 1;
  assert.equal(isNewCreationRequest(1, lastConsumedRequest), false);

  // Case 2: the direct Create Offer controls remain local explicit actions.
  assert.match(chooserSource, /onClick=\{\(\) => setIsCreationMenuOpen\(true\)\}/);

  // Case 4 / 5: revision refreshes and Catalog/Catalog + Verse remounts do
  // not replay the already-consumed request id.
  assert.equal(isNewCreationRequest(1, 1), false);
  assert.match(chooserSource, /const lastCreationRequestRef = useRef\(creationRequest\)/);
  assert.match(chooserSource, /isNewCreationRequest\(creationRequest, lastCreationRequestRef\.current\)/);
  assert.doesNotMatch(chooserSource, /if \(creationRequest > 0\) setIsCreationMenuOpen/);

  // Case 6: a new App/project starts with no pending event, so an old
  // project request cannot leak into it.
  assert.equal(isNewCreationRequest(0, 0), false);
  assert.match(appSource, /const \[creationChooserRequest, setCreationChooserRequest\]/);
  assert.match(appSource, /const requestOfferCreation = \(\) => setCreationChooserRequest\(request => request \+ 1\)/);

  // Case 7: merely having an entitlement without an offer is not an opener;
  // no derived catalog condition is allowed to drive the chooser effect.
  assert.doesNotMatch(chooserSource, /entitlements\.length[\s\S]{0,160}setIsCreationMenuOpen\(true\)/);
});

test('paid-random guidance separates the optional Transaction Manager field from the required island disclosure', () => {
  const modalSource = read(path.join('src', 'components', 'EntitlementModal.tsx'));
  const cardSource = read(path.join('src', 'components', 'EntitlementCard.tsx'));
  const presetSource = read(path.join('src', 'constants', 'presets.ts'));
  const readmeSource = read('README.md');
  assert.match(modalSource, /Optional odds disclosure/);
  assert.match(modalSource, /Accurate numerical odds are required before purchase/);
  assert.match(modalSource, /optional: enter them here/);
  assert.match(modalSource, /elsewhere in your island and clearly direct players there/);
  assert.match(modalSource, /Leaving it empty is allowed in Transaction Manager/);
  assert.match(cardSource, /No odds entered in Transaction Manager/);
  assert.match(presetSource, /optional Transaction Manager odds disclosure field/);
  assert.match(readmeSource, /Transaction Manager's odds field is optional/);
});

test('catalog consequential gameplay badge is compact, intentional, and clearly labeled', () => {
  const cardSource = read(path.join('src', 'components', 'EntitlementCard.tsx'));
  assert.match(cardSource, /item\.flags\.consequentialToGameplay/);
  assert.match(cardSource, /bg-orange-500\/15 text-orange-300 border border-orange-500\/30 px-2 py-0\.5 rounded-md/);
  assert.match(cardSource, /<Gamepad2 className="w-3 h-3" aria-hidden="true" \/>/);
  assert.match(cardSource, /<span>Con\. to Gameplay<\/span>/);
  assert.doesNotMatch(cardSource, /Gameplay\s+Stat/);
});

test('standalone startup paints before discovery and automatically installs its UEFN connector', () => {
  const programSource = read(path.join('electron', 'main.ts'));
  const discoverySource = read(path.join('electron', 'projectDiscovery.ts'));
  const bridgeSource = read(path.join('electron', 'bridgeSession.ts'));
  const nativeSource = read(path.join('electron', 'nativeWindows.ts'));
  const preloadSource = read(path.join('electron', 'preload.ts'));
  const launcherMarkup = read(path.join('electron', 'launcher.html'));
  const launcherScript = read(path.join('electron', 'launcher.js'));
  const serverSource = read(path.join('server', 'index.ts'));
  assert.match(programSource, /await loadUrlExpecting\(target, launcherUrl, 'launcher'/);
  assert.match(programSource, /await loadProjectCandidates\(target\);/);
  assert.match(programSource, /contextIsolation:\s*true/);
  assert.match(programSource, /nodeIntegration:\s*false/);
  assert.match(programSource, /sandbox:\s*true/);
  assert.match(preloadSource, /contextBridge\.exposeInMainWorld\('uemDesktop'/);
  assert.match(launcherScript, /launcher\.onState\(applyState\)/);
  assert.match(launcherMarkup, /class="adept"/);
  assert.match(launcherMarkup, /uem-icon\.svg/);
  assert.doesNotMatch(launcherMarkup, /Region = new Region/);
  assert.doesNotMatch(discoverySource, /recursive:\s*true/);
  assert.match(discoverySource, /IGNORED_DIRECTORIES/);
  assert.match(read('shared/editorLifecycle.ts'), /Successfully opened project/);
  assert.match(discoverySource, /EditorPerProjectUserSettings\.ini/);
  assert.match(discoverySource, /bEnablePythonForProject/);
  assert.match(bridgeSource, /UEM_PROJECT_FILE/);
  assert.match(bridgeSource, /active-session\.json/);
  assert.match(bridgeSource, /connectorBootstrapCommand\(appRoot\)/);
  assert.doesNotMatch(bridgeSource, /UEM_AUTO_CONNECTOR_BEGIN|init_unreal\.py/);
  assert.match(read('electron/connectorBootstrap.ts'), /uefn_auto_connector\.py/);
  assert.match(bridgeSource, /UEM_AUTO_CONNECTOR_INSTALLED/);
  assert.match(read('uefn_auto_connector.py'), /_session_matches_this_project/);
  assert.match(read('entitlement_manager.py'), /attach_to_standalone_session/);
  assert.match(serverSource, /selectedProjectIsActiveInUefn/);
  assert.match(serverSource, /\/api\/editor\/status/);
  assert.match(bridgeSource, /watchForEditorBootstrap/);
  assert.match(bridgeSource, /projectIsOpen(?:Async)?\(projectFile/);
  assert.match(bridgeSource, /editorBootstrapWatcher = setInterval/);
  assert.match(read(path.join('electron', 'bootstrapPolicy.ts')), /maxAttempts = 3/);
  assert.match(read(path.join('electron', 'bootstrapPolicy.ts')), /bounded-bootstrap-attempts-exhausted/);
  assert.match(discoverySource, /readEditorLog/);
  assert.match(serverSource, /readEditorLog/);
  assert.match(bridgeSource, /bootstrapOpenEditor/);
  assert.doesNotMatch(bridgeSource, /py import uefn_auto_connector/);
  assert.match(bridgeSource, /connectorAlive/);
  assert.match(bridgeSource, /tryEpicBootstrap/);
  assert.match(bridgeSource, /sendUefnConnectorCommand/);
  assert.match(nativeSource, /FindWindowW/);
  assert.match(nativeSource, /SendInput/);
  assert.match(nativeSource, /GetForegroundWindow/);
  assert.doesNotMatch(nativeSource, /managerWindow\.focus/);
  assert.match(serverSource, /uefnIsRunning/);
  assert.match(serverSource, /differentProjectOpen/);
  assert.match(serverSource, /connectionState/);
  assert.match(serverSource, /projectOpening/);
  assert.match(read(path.join('shared', 'editorState.ts')), /python-required/);
  assert.match(read(path.join('electron', 'navigation.ts')), /SerializedAsyncOperation/);
  assert.match(programSource, /Expected navigation failure deferred pending destination proof/);
  assert.match(programSource, /Navigation destination verified/);
  assert.match(programSource, /UEM_TEST_HIDDEN/);
  assert.doesNotMatch(programSource, /isExpectedNavigationAbort\(\{ expected: expectedNavigation, error \}/);
  assert.match(read(path.join('electron', 'launcherProtocol.ts')), /readFile\(asset\.path\)/);
  assert.doesNotMatch(programSource, /net\.fetch\(pathToFileURL/);
  assert.match(read(path.join('server', 'index.ts')), /catalogEventStreams/);
  assert.match(programSource, /switchOperation\.run/);
  assert.match(read(path.join('src', 'components', 'Header.tsx')), /isSwitchingProject/);
  assert.match(serverSource, /createProjectBackup/);
  assert.doesNotMatch(`${bridgeSource}\n${serverSource}`, /\.uem-backups|path\.join\(contentRoot, '\.backups'\)/);
  assert.match(read('src/components/EditorConnectionBar.tsx'), /UEFN connected/);
  assert.match(read('src/components/EditorConnectionBar.tsx'), /Different project open/);
  assert.match(read('src/components/EditorConnectionBar.tsx'), /UEFN closed/);
});

test('launcher uses anti-aliased painted surfaces and a high-resolution mark', () => {
  const launcherSource = read(path.join('electron', 'launcher.html'));
  const packageSource = read(path.join('scripts', 'build-release.ps1'));
  assert.match(launcherSource, /linear-gradient/);
  assert.match(launcherSource, /uem-icon\.svg/);
  assert.match(packageSource, /electron\\assets\\uem-icon\.ico/);
});

test('ADEPT credit bubbles enlarge the visible logo rather than its transparent canvas', () => {
  const launcherSource = read(path.join('electron', 'launcher.html'));
  const headerSource = read(path.join('src', 'components', 'Header.tsx'));
  assert.match(launcherSource, /class="adept-logo"/);
  assert.match(launcherSource, /\.adept-logo\{display:flex;align-items:center;justify-content:center;width:46px;height:26px/);
  assert.match(launcherSource, /\.adept-logo img\{[^}]*width:42px;height:42px/);
  assert.doesNotMatch(launcherSource, /\.adept-logo img\{[^}]*transform:/);
  assert.match(headerSource, /overflow-hidden/);
  assert.match(headerSource, /scale\(1\.5\)/);
  assert.doesNotMatch(`${launcherSource}\n${headerSource}`, /scaleY\(/);
});

test('country flags use a guttered, lossless atlas rather than sampling adjacent tiles', () => {
  const spriteBuilder = read(path.join('scripts', 'build-flag-sprite.mjs'));
  const restrictionEditor = read(path.join('src', 'components', 'OfferRestrictionsEditor.tsx'));
  assert.match(spriteBuilder, /const gutter = 2/);
  assert.match(spriteBuilder, /lossless: true/);
  assert.match(restrictionEditor, /const cellWidth = 26/);
  assert.match(restrictionEditor, /const gutter = 1/);
});

test('native select focus uses the shared border without a detached platform halo', () => {
  const stylesheet = read('src/index.css');
  const focusRule = stylesheet.match(/\.utm-native-select:focus,[\s\S]*?\n\}/)?.[0] ?? '';
  assert.match(focusRule, /outline:\s*none/);
  assert.match(focusRule, /border-color:\s*var\(--border-focus\)/);
  assert.match(focusRule, /box-shadow:\s*none/);
  assert.doesNotMatch(focusRule, /outline:\s*2px/);
});

test('4.3.5 Offer Editor polish has stable geometry, shared text focus, and clipped textareas', () => {
  const stylesheet = read('src/index.css');
  const modalSource = read('src/components/EntitlementModal.tsx');
  const bundleSource = read('src/components/BundleManager.tsx');
  const rendererSource = read('scripts/verify-electron-ui.cjs');
  assert.match(stylesheet, /\.utm-native-field:focus,[\s\S]*outline:\s*none\s*!important/);
  assert.match(stylesheet, /\.utm-native-field:focus,[\s\S]*border-color:\s*var\(--border-focus\)\s*!important/);
  assert.match(stylesheet, /\.utm-native-field:focus,[\s\S]*box-shadow:\s*none\s*!important/);
  assert.match(stylesheet, /\.utm-native-textarea-shell:focus-within[\s\S]*border-color:\s*var\(--border-focus\)\s*!important/);
  assert.match(modalSource, /h-\[90vh\][\s\S]*max-h-\[860px\]/);
  assert.doesNotMatch(modalSource, /showAdvanced\s*\?\s*'font-mono'/);
  assert.match(modalSource, /role="tablist"[^>]*overflow-hidden/);
  assert.doesNotMatch(modalSource, /role="tablist"[^>]*overflow-x-auto/);
  assert.match(modalSource, /min-w-0 flex-1 justify-center whitespace-nowrap/);
  assert.match(modalSource, /id="offer-editor-footer"[^>]*px-6 py-4/);
  assert.match(modalSource, /utm-native-textarea-shell/);
  assert.match(modalSource, /resize-none overflow-x-hidden overflow-y-auto/);
  assert.match(bundleSource, /utm-native-field/);
  assert.match(bundleSource, /utm-native-textarea-shell/);
  assert.match(bundleSource, /resize-none overflow-x-hidden overflow-y-auto/);
  for (const helper of ['offerEditorGeometry', 'assertOfferFooterLayout', 'assertOfferTabLayout', 'assertTextareaPresentation', 'assertStableOfferTabs']) assert.match(rendererSource, new RegExp(`async function ${helper}`));
  assert.match(rendererSource, /tabListScrollWidth <= report\.tabListClientWidth/);
  assert.match(rendererSource, /fontFamily/);
  assert.match(rendererSource, /footerPaddingBottom/);
});

test('Electron renderer acceptance owns a deterministic showcase fixture and supports packaged app roots', () => {
  const rendererSource = read('scripts/verify-electron-ui.cjs');
  assert.match(rendererSource, /npm run showcase:fixture/);
  assert.match(rendererSource, /UEM_SHOWCASE_OUTPUT/);
  assert.match(rendererSource, /UEM_UI_APP_ROOT/);
  assert.doesNotMatch(rendererSource, /UTM_Demo|Documents.*UEFN Projects|sourceProjectRoot/);
});

test('release shell uses stable application identity and versioned artifacts', () => {
  const version = JSON.parse(read('version.json')).version as string;
  const packageVersion = JSON.parse(read('package.json')).version as string;
  const builder = JSON.parse(read('electron-builder.json')) as { appId: string; productName: string; executableName: string; nsis: { artifactName: string; oneClick: boolean; perMachine: boolean; createDesktopShortcut: boolean }; win: { electronLanguages: string[] } };
  const releaseScript = read(path.join('scripts', 'build-release.ps1'));
  assert.equal(builder.appId, 'AD3PTInteractive.UEFNEntitlementManager');
  assert.equal(builder.productName, 'UEFN Transaction Manager');
  assert.equal(builder.executableName, 'UEFN Transaction Manager');
  assert.equal(builder.nsis.artifactName, 'UEFN-Transaction-Manager-Setup-${version}.${ext}');
  assert.equal(builder.nsis.oneClick, true);
  assert.equal(builder.nsis.perMachine, false);
  assert.equal(builder.nsis.createDesktopShortcut, true);
  assert.equal((builder.nsis as { include?: string }).include, 'electron/installer.nsh');
  assert.deepEqual(builder.win.electronLanguages, ['en-US']);
  assert.ok(releaseScript.includes('UEFN-Transaction-Manager-Setup-$appVersion.exe'));
  assert.ok(releaseScript.includes('UEFN-Transaction-Manager-$appVersion-Portable.zip'));
  assert.ok(releaseScript.includes('UEFN-Transaction-Manager-Installer.exe'));
  assert.ok(releaseScript.includes('portable.json'));
  assert.match(releaseScript, /electron\\installer\.nsh/);
  assert.equal(packageVersion, version);
  assert.match(version, /^\d+\.\d+\.\d+(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/);
});

test('the idle catalog runs no looping animations (they keep the GPU busy next to UEFN)', () => {
  assert.doesNotMatch(read('src/index.css'), /animation:[^;]*\binfinite\b/);
  const sources = fs.readdirSync(path.join(root, 'src', 'components')).filter(name => name.endsWith('.tsx'))
    .map(name => read(path.join('src', 'components', name)));
  for (const source of sources) assert.doesNotMatch(source, /\banimate-(?:pulse|ping|bounce)\b/);
});
