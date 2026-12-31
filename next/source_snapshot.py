"""Deterministic source-only archive from the isolated worktree. No Git mutation."""
from pathlib import Path as P
from zipfile import ZipFile,ZipInfo,ZIP_DEFLATED
import hashlib,io,re,subprocess,tempfile
ROOT=P(__file__).resolve().parents[1]
# Test input only. No marketing copy, recordings, credentials or generated results.
REVIEW_FIXTURES = {'next/launch/pass-review/workflow/' + name for name in (
    'agent_review.py','test_agent_review.py','catalog.json','owner.json','new-player.json',
    'selection.json','pass-700.json','preview-plus-50.json')}
# Include the reviewed customer layout and acceptance tools in both independent
# builds. The digest of the archive itself is supplied out of band.
DELIVERY_TOOLS = {'scripts/utm5-release/' + name for name in (
    'candidate.py','check_dispatch.py','delivery.py','downloads.py','manual.py','manual_check.py','windows_manual.py',
    'phase_review.py',
    'guest-state.ps1','private_delivery.py','registered.py','registered_checks.py',
    'manual/START.md','manual/LINUX.md','manual/EXAMPLE.md','MANUAL-CHECKS.md')}
def digest(b):return hashlib.sha256(b).hexdigest()
def collect():
    files={f:(ROOT/f).read_bytes() for f in ['LICENSE','public/uem-mark.svg','electron/assets/uem-icon.ico','electron/assets/adept-insignia.png']}
    for name in sorted(DELIVERY_TOOLS):
        path=ROOT/name
        if path.is_symlink() or not path.is_file() or path.stat().st_size>128*1024:
            raise ValueError('Review delivery input '+name)
        files[name]=path.read_bytes()
    paths=subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','-z','--','next','.github/workflows/utm5-offline.yml'],cwd=ROOT).split(b'\0')
    for raw in paths:
        if not raw:continue
        f=raw.decode()
        if f in ('next/CHECKPOINT.md','next/CONTINUATION.md'):continue
        if f.startswith('next/launch/') and f not in REVIEW_FIXTURES:continue
        p=ROOT/f
        if any(x in p.relative_to(ROOT).parts for x in ('target','.git','node_modules','__pycache__','evidence','dist')):continue
        if p.name in ['dependencies.json','core-dependencies.json','windows-core.json']:continue
        if not p.exists():continue
        if p.name not in ('.gitignore','.gitattributes','utm-studio','dlopen2.LICENSE') and p.suffix.lower() not in ['.md','.rs','.toml','.lock','.json','.js','.css','.html','.cmd','.ps1','.py','.ts','.mjs','.cjs','.nsh','.yml','.yaml','.sh','.fixture','.golden','.png','.txt','.svg','.ico','.in','.nsi']:
            raise ValueError(f'Unreviewed entry type {f}')
        if p.is_symlink() or p.stat().st_size>2**21:raise ValueError(f'Not a source file {f}')
        files[f]=p.read_bytes()
        # Keep receipt descriptions readable when private evidence isn't packaged.
        if f in ('next/BENCHMARKS.md','next/MIGRATION-TESTS.md','next/LINUX-PROOF.md'):
            files[f]=re.sub(rb'\[([^\]]+)\]\(studio/evidence/[^)]+\)',rb'\1 (private receipt)',files[f])
        if f=='next/LINUX-PROOF.md':
            files[f]=re.sub(rb'libfile'+rb'_[a-f0-9]{32}',b'private receipt retained by coordinator',files[f])
        if any(marker in files[f].lower() for marker in (str(P.home()).lower().encode('utf8'), P.home().as_posix().lower().encode('utf8'), b'libfile'+b'_', b't3-thread'+b'://', b'authorization: bearer '+b'eyj')):
            raise ValueError('Inspect private source identifiers in '+f)
    for k in ['next/'+name for name in ['LINUX-ACCEPTANCE.md','brand/utm.ico','brand/utm-mark.svg','brand/utm-128.png','studio/assets/utm-placeholder.png','src/wine.rs','src/wine/session.rs','src/wine/http.rs','src/checks.rs','src/lab.rs','src/review.rs','tests/linux_studio.py','tests/wayland.sh','studio/src/lab.js','studio/src/monitor.rs','studio/src/capture.rs','studio/src/checks.js','tests/validator-tag.json','studio/src/artwork.js','studio/src/review.js','studio/src/development.js','Cargo.lock','studio/Cargo.lock','linux/Cargo.lock','desktop/Cargo.lock']]:
        assert k in files,k
    for k in ['next/'+name for name in ('LINUX-RUN.md','tests/linux_release.sh','tests/verify_linux_release.py','tests/native_pair.py','tests/linux_distribution.py','tests/update_fixture.py','distribution.py','third_party.py','package_native.py','audit/x86_64-unknown-linux-gnu/core.json','audit/x86_64-unknown-linux-gnu/studio.json')]:
        assert k in files,k
    for k in ['next/studio/distribution/'+name for name in ('README.md','utm-studio','user-install.py','test-package.py','package.py','menu-x11.sh','measure-x11.py','weston-test.sh')]:
        assert k in files and b'\r' not in files[k],k
    for k in ['next/notices/dlopen2-LICENSE.txt','next/studio/distribution/dlopen2.LICENSE']:
        assert digest(files[k])=='39fa265207450e77c62e90c5594a06c085b655d8374c7ced4bf7894b6bd95dd2'
    assert all(b'\r' not in v for k,v in files.items() if k.endswith('.sh'))
    for name in ('bridge/provenance.py','bridge/assemble.py','tests/bridge_sources.py','WINDOWS-BUILD.md','MIGRATION.md','src/rpc.rs','tests/stdio-client.mjs','studio/src/project_options.rs','studio/src/work_copies.rs','studio/src/regions.js','studio/src/regions.css','studio/src/guides.js','studio/src/acceptance.js','agent-skill/SKILL.md','src/packages/skills.rs','src/preset.rs','tests/tagged_preset.py','tests/legacy-preset.json','tests/legacy-preset.fixture','tests/skill.py','tests/guide_history.py','tests/guide-history.json','tests/tagged_backup.py','tests/tagged-project-backups.fixture','tests/shared_session.py','tests/legacy-mcp-config.json','tests/windows_release.ps1','src/command_help.rs','notice_index.py','tests/notices.py','tests/packaged_recovery.py','tests/packaged-recovery.ps1','tests/tagged_matrix.py','tests/generated-cases.json','tests/linux_interruption.py','tests/linux_saved.py','studio/src/startup.rs','tests/parity_inventory.py','tests/legacy-inventory.json','LEGACY-COVERAGE.md','tests/tagged_icons.py','studio/src/media/project_previews.rs','src/compiler_cli.rs','src/templates.json','src/templates.rs','studio/src/composer.js','studio/src/composer.css','src/lab/saved.rs','studio/renderer_names.rs','studio/tests/renderer.rs','studio/src/saved.js','studio/src/saved.css','studio/src/matrix.js','studio/src/matrix.css','tests/matrix_fixture.py','tests/packaged_matrix.py','tests/packaged-matrix.ps1','studio/src/bench.rs','tests/packaged_checks.py','tests/packaged-checks.ps1','tests/packaged-ui.ps1','tests/packaged_layout.py','tests/packaged-layout.ps1','tests/bridge_receipts.cjs','tests/legacy_config.cjs','release_build.py','tests/build_paths.py','tests/compare_builds.py','tests/studio_modes.py','tests/legacy_lineage.py','tests/legacy_sources.py','tests/legacy_profile.py','tests/windows_legacy.py','tests/legacy-origin.cjs','tests/archived-updater.cjs','tests/archived_updater.py','tests/portable_normal.py','tests/nsis_payload.py','REPRODUCIBILITY.md'):
        assert 'next/'+name in files,name
    if digest(files['next/tests/tagged-project-backups.fixture'])!='bd57e4090edf6fa8bc56597402d2cb2e5b9253ea22dde1baac32d6056c6a9382':
        raise ValueError('Check the v4.6.1 backup fixture against its original revision')
    assert REVIEW_FIXTURES <= files.keys() and 'next/tests/catalog_review.py' in files
    assert len([n for n in files if n.endswith('/Cargo.lock')])==4
    assert len([n for n in files if n.startswith('next/agent-skill/')])==10
    return files
def archive_bytes(files):
    index=''.join(digest(v)+'  '+k+'\n' for k,v in sorted(files.items())).encode('utf-8')
    buf=io.BytesIO()
    with ZipFile(buf,'w',ZIP_DEFLATED) as z:
        for k,b in sorted({**files,'SHA256SUMS':index}.items()):
            info=ZipInfo(k,(2026,12,29,0,0,0));info.create_system=3
            info.external_attr=(0o100755 if k.endswith(('.sh','/utm-studio','/user-install.py')) else 0o100644)<<16
            z.writestr(info,b,compress_type=ZIP_DEFLATED,compresslevel=9)
    return buf.getvalue(),index
def pack():
    files=collect()
    body,index=archive_bytes(files)
    target=ROOT/'next/target'
    target.mkdir(exist_ok=True)
    out=target/('utm-source-'+digest(body)[:16]+'.zip')
    if not out.exists():out.write_bytes(body)
    assert digest(out.read_bytes())==digest(body)
    with tempfile.TemporaryDirectory(prefix='utm-src-check-') as d,ZipFile(out) as z:
        assert not z.testzip()
        z.extractall(d)
        for row in (P(d)/'SHA256SUMS').read_text().splitlines():
            h,k=row.split('  ',1)
            assert digest((P(d)/k).read_bytes())==h==digest(files[k])
        for name in ['','desktop','studio','linux']:
            folder=P(d)/'next'/name
            subprocess.run(['cargo','metadata','--no-deps','--format-version','1','--locked','--offline'],cwd=folder,check=True,stdout=subprocess.DEVNULL)
    side=out.with_suffix('.SHA256SUMS')
    if not side.exists():side.write_bytes(index)
    assert side.read_bytes()==index
    print(out.name,len(files),'files',len(body),'bytes',digest(body))
    print(side.name,len(index),'bytes',digest(index))
    for k in sorted(files):
        if k.endswith('/Cargo.lock'):print(k,digest(files[k]))
if __name__=='__main__':pack()
