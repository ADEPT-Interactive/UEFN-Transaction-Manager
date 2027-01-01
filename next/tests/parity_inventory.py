"""Trace the complete 4.6.1 tree and published interfaces to maintained native work.
No network, writes to the checkout only with --refresh, no execution of legacy code.
"""
from pathlib import Path as P
import argparse, ast, json, re, subprocess
BASE=P(__file__).resolve().parents[1]
DATA=BASE/'tests/legacy-inventory.json'
DOC=BASE/'LEGACY-COVERAGE.md'
TAG="6f5d504dcd8bba5c438b82d014b314b11f49ae01"

def baseline():
    def git(*args):
        return subprocess.check_output(['git','-C',str(BASE.parent),*args],timeout=25)
    def read(path):
        return git('show',TAG+':'+path).decode('utf8')
    tree={}
    for row in git('ls-tree','-rz',TAG).strip(b'\0').split(b'\0'):
        fields,path=row.decode('utf8').split('\t',1)
        _,kind,blob=fields.split()
        assert kind=='blob'
        tree[path]=blob
    def unique(items):
        items=list(items)
        assert len(set(items))==len(items)
        return sorted(items)
    mcp=unique(re.findall(r"""\bserver\.registerTool\(\s*['"]([^'"]+)""",read('server/utmMcp.ts')))
    ipc=unique(re.findall(r"""\bipcMain\.\w+\(\s*['"]([^'"]+)""",read('electron/main.ts')))
    routes=unique(f'{m.upper()} {path}' for m,path in re.findall(
        r"""\b(?:app|router)\.(post|get|delete|put|patch|all)\(\s*['"]([^'"]+)""",read('server/index.ts')))
    manifests=unique(re.findall(r"^[ ]*'([a-z-]+)': [\{a-z]",read("shared/agentWorkflow.ts"),re.M))
    return dict(tag=TAG,files=tree,tools=mcp,ipc=ipc,routes=routes,manifests=manifests)

# Each line is a deliberate destination, not evidence that a native shell
# executed an old implementation. Evidence paths must exist in the source pin.
AREAS={
  'shell':('Window and navigation','The system web view hosts the embedded interface. Keyboard navigation, focus, responsive layouts, color and motion preferences use shared assets. Native window chrome replaces the Electron title bar. Physical display and screen reader sessions remain open.','studio/src/main.rs studio/src/app.js studio/src/navigation.js studio/src/design.css studio/src/acceptance.js studio/src/startup.rs'),
  'projects':('Projects and setup','Start from a descriptor, managed file, sample or recent project. Review the Content location, module names and custom target before connecting. No silent configuration of UEFN Python or Windows startup.','src/host.rs studio/src/workspace.rs studio/src/project_options.rs studio/src/incoming.rs tests/replay.py'),
  'offers':('Offer and bundle editing','Create and edit entitlements, alternates and bundles. Keep player restrictions, runtime modes, pricing, counts, editable bindings and stable identities together.','src/edit.rs src/mutation.rs studio/src/catalog.rs studio/src/inspector.js studio/src/composer.js src/templates.rs src/templates.json studio/src/regions.js tests/catalog.py'),
  'shops':('Membership and player experience','Manage the All Offers list and focused storefronts. Simulate eligible listings, ownership and prices, audit dependencies and run local lifecycle cases. No live orders are placed.','src/preset.rs src/lab.rs src/lab/audit.rs src/lab/matrix.rs src/lab/tests.rs studio/src/lab.js'),
  'checks':('Validation and guidance','Rust validates edits, records structured rules and allows a narrowly scoped repair of an invalid row. Compare cases with the tagged validator. Moderation advice cannot guarantee moderation approval.','src/checks.rs src/shape.rs studio/src/checks.js tests/tagged_validation.py tests/validator-tag.json'),
  'verse':('Verse and public API','Keep generated files, modules, device wiring, dynamic factories, editable helpers and API descriptions consistent. Check byte identity with real tagged examples. A compiled, published island requires separate evidence.','src/verse.rs src/verse/device.rs src/verse/integration.rs src/verse/managed.rs studio/src/reference.js tests/tagged_matrix.py tests/catalog.py'),
  'identity':('Existing projects','Preserve published API stems, Verse keys, retired identifiers and module configuration. Explicitly authorize proposed migrations. External gameplay evidence remains the owner’s responsibility.','src/identity.rs src/adoption.rs src/parity.rs desktop/src/agent/proposal.rs tests/tagged_adoption.py tests/parity.py'),
  'history':('Drafts, review and recovery','Review fields and Verse, batch, undo, save local work, recover earlier backups, sync and roll back. Keep source, descriptor, and copy digests separate.','desktop/src/model.rs studio/src/work_copies.rs studio/src/recovery.rs src/review.rs src/sync.rs src/catalog.rs tests/offline.py tests/packaged_recovery.py tests/linux_interruption.py'),
  'assets':('Artwork and textures','Inspect PNGs, review the local image and confirm any editor import or existing Texture2D adoption. The prior Windows live test predates this shell. The final editor package and Wine need real signoff.','studio/src/media.rs studio/src/media/project_previews.rs studio/src/artwork.js tests/tagged_icons.py src/assets.rs src/texture.py tests/editor_script.py LIVE.md'),
  'editor':('Editor identity and Workflow','Use the selected descriptor, process creation identity, current log and editor-owned listener. The compiler adapter rejects ambiguous targets and endpoint overrides. Offline replay covers failure handling. Wine and final live signoff remain open.','src/native.rs src/workflow.rs src/compiler_cli.rs src/wine/session.rs src/doctor.rs studio/src/monitor.rs tests/replay.py LIVE.md'),
  'agents':('Project agents and guides','Project-bound HTTP, shared revision, mutation lease, preflight and human approval. Support scoped or legacy client configuration, copyable setup and per-client guide installation. Offline stdio is a separate interface.','desktop/src/agent.rs desktop/src/agent/manifests.json src/command_help.rs src/rpc.rs src/mcp.rs src/packages/skills.rs tests/shared_session.py tests/legacy-mcp-config.json tests/http-client.mjs tests/stdio-client.mjs tests/guide_history.py tests/skill.py AGENTS-HTTP.md CONTRACT.md'),
  'handoff':('4.x handoff','The genuine legacy host remains on the old channel. It verifies, backs up and opens the separate native client only through the reviewed transition. No production changes. Exercise the registered Windows path in a separate disposable profile before promotion.','src/handoff.rs bridge/entry.cjs bridge/resume.cjs bridge/transition.cjs tests/handoff.py tests/interactive_bridge.py MIGRATION-TESTS.md'),
  'updates':('Updates and packaging','Retain separate legacy installer and portable paths. Verify native local packages, compare selected builds and keep rollback available. Production promotion, publisher and registered-install checks remain gated.','src/packages.rs src/packages/selection.rs package_native.py studio/distribution/package.py tests/native_pair.py tests/windows_install.py tests/portable.py OFFLINE-UPDATES.md'),
  'policy':('Distribution and repository governance','Keep the ADEPT license, third-party notices, private proof boundaries and existing repository governance. Replace the production Node toolchain with Cargo and offline tests. Production workflows remain untouched.','audit.py third_party.py notice_index.py tests/notices.py DEPENDENCIES.md source_snapshot.py tests/linux_release.sh tests/windows_release.ps1 WINDOWS-BUILD.md LINUX-RUN.md'),
  'brand':('Brand, examples and help','Use the updated UTM mark, original project art, built-in example, player preview and real Studio captures. Keep old release notes and public links for existing users. Campaign masters and captured evidence remain outside the source-only archive.','brand/utm-mark.svg studio/src/art.js studio/src/catalog.rs studio/src/acceptance.js README.md')
}

# Full directory and filename matching. Unknown executable paths force review.
RULES={
'shell':'''src/App src/main src/index src/components/BrandControls src/components/ConfirmDialog src/components/DesktopTitleBar src/components/DraftConfirmDialog src/components/Header src/hooks/* src/types/assets.d src/types/desktop-api.d src/services/clipboard src/services/externalLink electron/contracts electron/launcherProtocol electron/main electron/nativeWindows electron/navigation electron/preload electron/security scripts/verify-electron-navigation scripts/verify-electron-ui tests/manager-ux.test tests/native-windows.test tests/electron-security.test tests/navigation-regressions.test tests/ui-regressions.test index''',
'projects':'''src/components/SetupPanel src/components/ProjectSettingsModal src/constants/pythonSetup electron/launcher electron/projectDiscovery shared/assetMount shared/pythonEnablement tests/project-discovery.test''',
'offers':'''src/components/BundleManager src/components/EntitlementCard src/components/EntitlementList src/components/EntitlementModal src/components/NumericInput src/components/OfferRestrictionsEditor src/components/VBucksIcon src/components/VBucksPriceControl src/constants/offerRestrictions src/constants/presets src/services/catalogMutationPayloads src/services/catalogSession src/services/creationIntent src/services/duplicateEntitlement src/services/dynamicOffers src/types/entitlement tests/catalog-session.test tests/dynamic-offers.test scripts/build-flag-sprite''',
'shops':'''src/components/OfferDisplayManager src/services/storefrontMembership tests/storefront-membership.test''',
'checks':'''src/components/ValidationReportModal src/constants/marketplaceValidation src/constants/moderationRules src/services/validator tests/marketplace-validation.test''',
'verse':'''src/components/VerseApiReference src/components/VersePreview src/services/editableBindings src/services/generatedSymbols src/services/integrationContract src/services/verseApiReference src/services/verseGenerator src/services/verseParser tests/generator.test tests/editable-bindings.test tests/integration-contract.test tests/public-api-contract.test tests/public-api-fixture tests/fixtures/phase21-complex-project docs/GENERATED_PUBLIC_API_CONTRACT docs/GENERATED_VERSE_REFERENCE''',
'identity':'''src/services/publicIdentity src/services/verseIdentity src/services/migrationParity tests/durable-migration-regression.test tests/fixtures/durable-migration-fixture tests/fixtures/flashlight-tag-identity-fixture tests/flashlight-tag-identity.test tests/generated-api-migration.test tests/migrationParity.test tests/verse-identity.test docs/STABLE_GENERATED_IDENTIFIERS''',
'history':'''src/services/fileService src/services/draftSnapshots src/services/projectSchema shared/projectBackups src/components/BackupRestoreModal tests/fileService.test''',
'assets':'''src/components/ImageUploadZone src/components/PlaceholderIcon src/constants/placeholderIcon src/services/textureDimensions server/iconPreviews server/managedAssets server/textureImporter tests/managed-assets.test tests/textureImporter.test''',
'editor':'''src/components/EditorConnectionBar shared/editorLifecycle shared/editorState shared/editorLog server/verseCompiler server/workflowClient electron/bootstrapPolicy electron/bridgeSession electron/connectorBootstrap electron/epicBootstrap electron/logRetention entitlement_manager uefn_auto_connector scripts/verify-electron-lifecycle scripts/verse-compiler-cli tests/editor-state-precedence.test tests/lifecycle-regressions.test tests/test_entitlement_manager tests/workflowClient.test docs/CONNECTION_AND_EVENTS_INVESTIGATION docs/STARTUP_SEQUENCE_TESTING docs/VERSE_COMPILER''',
'agents':'''src/components/AgentIntegrationPanel server/agentActivity server/agentPreflight server/agentSetup server/utmMcp server/index server/security shared/agentWorkflow skills/* tests/agent-activity.test tests/agent-preflight.test tests/agent-setup.test tests/agent-skill.test tests/server-security.test tests/utm-mcp.test docs/AGENT_INTEGRATION''',
'handoff':'''electron-builder electron/installer electron/portable-update-helper electron/portableUpdate scripts/verify-installer-upgrade tests/portable-update-helper.test''',
'updates':'''src/components/UpdateCard src/services/update electron/updateManager electron/distributionMode scripts/build-release scripts/publish-updates scripts/setup scripts/update-retention scripts/verify-release scripts/verify-version tests/distribution.test tests/release-readiness.test tests/update-retention.test tests/updater.test docs/DISTRIBUTION version''',
'policy':'''.github/* .gitignore .npmrc .node-version CLA-ACCEPTANCE CLA CONTRIBUTING LICENSE SECURITY THIRD_PARTY_NOTICES package package-lock tsconfig tsconfig.electron tsconfig.node vite.config postcss.config tailwind.config scripts/check-repository-privacy''',
'brand':'''README-USER README src/constants/docs src/services/showcaseMode tests/showcase-captures.test tests/release-notes.test electron/assets/* public/* docs/assets/* docs/screenshots/* docs/showcase/* scripts/capture-showcase scripts/create-showcase-project release-notes/*'''
}

def category(path):
    from fnmatch import fnmatchcase
    key=P(path).with_suffix('').as_posix()
    hits=[name for name,patterns in RULES.items() if any(fnmatchcase(key,p) for p in patterns.split())]
    return hits

def consistency(source):
    assert source['tag']==TAG and len(source['files'])==255
    assert len(source['tools'])==28 and len(source['ipc'])==15 and len(source['manifests'])==9 and len(source['routes'])==32
    assert all(len(h)==40 and re.fullmatch('[0-9a-f]+',h) for h in source['files'].values())
    orphan={k:category(k) for k in source['files'] if len(category(k))!=1}
    assert not orphan,orphan
    assert set(RULES)==set(AREAS)
    for _,_,paths in AREAS.values():
        for relative in paths.split():
            assert (BASE/relative).is_file(),relative
    sdk=(BASE/'tests/http-client.mjs').read_text('utf8')
    expected=ast.literal_eval(re.search(r'listTools\(\).*?name\)\.sort\(\),(\[.*?\])\.sort\(\)',sdk).group(1))
    assert sorted(expected)==sorted(source['tools']+['utm_lab','utm_changes','utm_diagnostics','utm_templates'])
    specs=json.loads((BASE/'desktop/src/agent/manifests.json').read_bytes())
    assert sorted(m['operation'] for m in specs)==source['manifests']
    assert set(ipc)==set(source['ipc'])
    assert set(routes)==set(source['routes'])

ipc={
'uem:clipboard:write-text':'Copy through explicit Studio controls for config, API, diagnostics or visible code',
'uem:editor:reconnect':'Editor → Check editor or check again, with project and process identity checks',
'uem:launcher:get-state':'Workspace start page, recent descriptors and project discovery',
'uem:launcher:browse':'Open project or file through the system chooser',
'uem:launcher:select':'Select a discovered descriptor in Projects or Quick find',
'uem:launcher:confirm':'Confirm replacement when leaving a draft. Failed opens retain the current workspace',
'uem:external:open':'Retired arbitrary external navigation. Local guides and copied instructions replace shell navigation',
'uem:agent:open-skill-location':'Agent access → reveal the reviewed client guide location',
'uem:window:dirty':'Pending inspector and shared revision tracked in process, guarded dirty close',
'uem:window:action':'OS window chrome and native close request',
'uem:update:get-state':'Settings → local update status, verified version and selected build',
'uem:update:check':'Review a local release manifest with an independent digest. No public polling in review builds',
'uem:update:download':'Intentional separation. The operator supplies an acquired package to the native stage operation',
'uem:update:dismiss':'Cancel review without selecting a build',
'uem:update:install':'Verified side-by-side staging and explicit selection. Registered channel promotion stays blocked',
}
routes={
'GET /api/health':'doctor, Studio diagnostics',
'POST /api/session/heartbeat':'Project identity rechecks and optional bounded monitor',
'POST /api/catalog/open':'Open the descriptor through Workspace',
'GET /api/catalog/snapshot':'HTTP MCP get_catalog_snapshot',
'POST /api/catalog/replace':'Review preset, migration or backup before apply',
'POST /api/catalog/mutate':'Shared Rust mutation model and revision-bound HTTP tools',
'GET /api/catalog/events':'In-process notifications update the same Studio draft. Agent clients re-read the revision',
'GET /api/agent-integration/status':'Agent access, scoped status and get_activity_status',
'POST /api/agent-integration/config':'Client-specific configuration for the active project',
'POST /api/agent-integration/setup':'Choose a client, review the guide change, then copy configuration',
'POST /api/agent-integration/copy-config':'Copy config in Agent access',
'POST /api/catalog/save':'Guarded Sync draft or user-approved save_catalog',
'POST /api/editor/bootstrap-status':'Editor connection evidence. No automatic editing of Python enablement',
'POST /api/editor/session':'Explicit project, current editor identity and matching descriptor log',
'GET /api/editor/status':'Editor status and diagnostic detail',
'GET /api/session/lease':'Owner-bound activity and short-lived approval state',
'POST /api/project/scan':'discover ROOT, Projects or quick find',
'GET /api/project/icon-preview/:assetFolderName/:assetName':'Artwork gallery scoped to selected project and texture identifiers',
'POST /api/verse/load':'Read and validate a managed source or preset',
'POST /api/verse/save':'Guarded sync or explicit export. No raw file-write HTTP operation',
'GET /api/backups':'Recovery with verified local, native and legacy entries',
'POST /api/backups/restore':'Review source and backup before restoration or draft import',
'POST /api/texture/import':'Explicit native texture import with the attached editor',
'POST /api/texture/adopt':'adopt_icon binds an existing verified Texture2D',
'GET /api/texture/import/next':'Retired Python polling queue. Native one-shot dispatch after approval',
'GET /api/texture/import/:jobId':'Current operation and bounded response through the worker',
'POST /api/texture/import/:jobId/normalize':'PNG decode and prepare locally before import',
'POST /api/texture/import/:jobId/result':'Verify the texture and surface the result or uncertainty',
'POST /api/texture/import/:jobId/retry':'Review uncertain state before another user-initiated import',
'POST /api/verse/compile':'F7 or verse-compile compile with an explicit project',
'POST /api/session/shutdown':'Stop agent access or close the native window',
'GET *':'Only the embedded document renders. No application HTTP server or external fallback',
}

def render(snapshot):
    out=["# 4.6.1 implementation map","",f"Pinned baseline `{TAG}`. Generated by [parity_inventory.py](tests/parity_inventory.py). [All source blob IDs](tests/legacy-inventory.json) are checked against the Git tree when `--tagged` is available. The assignment of a file records its destination. For passed tests and remaining release gates see [PARITY.md](PARITY.md).",
      "","## Source and evidence","","| Area | Native behavior and limits | Implementation or proof |","| --- | --- | --- |"]
    for title,note,paths in AREAS.values():
        refs=' · '.join(f'[{P(p).name}]({p})' for p in paths.split())
        out.append(f'| {title} | {note} | {refs} |')
    out.extend(["","## External client surface","","[Project HTTP contract](AGENTS-HTTP.md) covers the old `/mcp` transport and scoped URLs. The exact tool names below are compared with the real SDK test. Clients must still check the returned schema, identity, activity, latest revision and preflight. Native CLI stdio has its own read-only contract.",
      "","### Registered tools",""])
    out.extend('- `'+k+'`' for k in snapshot["tools"])
    out.extend(["","### Operation manifests","","Check external capabilities in the requesting agent. A manifest is never proof of successful editor, session, purchase or publishing work.",""])
    out.extend('- `'+k+'`' for k in snapshot["manifests"])
    out.extend(["","## Shell migration","","These 4.x channels were application internals. The old host keeps its own channels. The native client handles the workflows locally without exposing new loopback write routes or Electron IPC.",""])
    for heading,entries in [('Desktop commands',ipc),('Internal HTTP handlers',routes)]:
        out.extend(['### '+heading,'','| Legacy name | Native path or migration |','| --- | --- |'])
        out.extend(f'| `{key}` | {entries[key]} |' for key in sorted(entries))
        out.append('')
    out.extend(["## Complete tree","","Each of the 255 paths belongs to exactly one primary area. Tests and historical artifacts are included for traceability.",""])
    for area,(title,_,_) in AREAS.items():
        paths=[k for k in snapshot["files"] if area in category(k)]
        out.extend(['### '+title+' · '+str(len(paths)),''])
        out.extend('- `'+k+'`' for k in paths)
        out.append('')
    return '\n'.join(out)

def main():
    args=argparse.ArgumentParser()
    args.add_argument('--tagged',action='store_true')
    args.add_argument('--refresh',action='store_true')
    options=args.parse_args()
    if options.refresh and not options.tagged:
        args.error('Refresh from the pinned tag with --tagged.')
    source=baseline() if options.tagged else json.loads(DATA.read_bytes())
    consistency(source)
    expected=render(source).encode('utf8')
    if options.refresh:
        DATA.write_bytes((json.dumps(source,indent=2)+'\n').encode())
        DOC.write_bytes(expected)
    assert json.loads(DATA.read_bytes())==source,'Baseline differs'
    assert DOC.read_text('utf8').encode()==expected,'Regenerate the legacy map'
    print('Verified mapping for',len(source['files']),'files,',len(source['tools']),'tools,',len(source['manifests']),'manifests,',len(ipc),'IPC and',len(routes),'internal HTTP handlers.')
if __name__=='__main__':
    main()
