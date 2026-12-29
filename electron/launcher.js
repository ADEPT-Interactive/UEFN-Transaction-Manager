const state = { projects: [], selectedId: null, status: 'Finding active and recent UEFN projects…', busy: false, showcaseMode: false };
let updateState = null;
const byId = id => document.getElementById(id);

const discordMark = document.querySelector('#discord svg');
if (discordMark) {
  const canonicalDiscordMark = document.createElement('img');
  canonicalDiscordMark.className = 'discord-mark';
  canonicalDiscordMark.src = '/discord-icon.svg';
  canonicalDiscordMark.alt = '';
  discordMark.replaceWith(canonicalDiscordMark);
}

function render() {
  const status = byId('status');
  status.textContent = state.status;
  status.className = state.scanning ? 'scan-status' : '';
  const query = byId('search').value.trim().toLowerCase();
  const list = byId('projects');
  const scrollTop = list.scrollTop;
  const focusedProjectId = document.activeElement?.dataset?.projectId;
  list.replaceChildren();
  const matches = state.projects.filter(project => !query || project.name.toLowerCase().includes(query) || project.projectFile.toLowerCase().includes(query));
  for (const project of matches) {
    const item = document.createElement('button');
    item.type = 'button';
    item.className = `project${project.id === state.selectedId ? ' selected' : ''}`;
    item.dataset.projectId = project.id;
    item.setAttribute('aria-pressed', String(project.id === state.selectedId));
    item.disabled = state.busy;
    const name = document.createElement('div');
    name.className = 'project-name';
    name.textContent = project.name;
    const projectPath = document.createElement('div');
    projectPath.className = 'project-path';
    projectPath.textContent = state.showcaseMode ? 'Example UEFN project' : project.projectFile;
    const metadata = document.createElement('div');
    metadata.className = 'project-meta';
    metadata.textContent = `${project.sourceLabel} · ${project.pythonEnabled ? 'Python enabled' : 'Native asset changes need Python'}`;
    item.append(name, projectPath, metadata);
    if (project.firstRunBlocker || (!project.utmInitialized && project.isActive)) {
      const setup = document.createElement('div');
      setup.className = 'project-meta setup-note';
      setup.textContent = project.firstRunBlocker === 'python'
        ? (project.pythonState === 'local-disabled' ? 'First setup: Tools → Enable Python on this PC' : 'First setup: enable Python Editor Scripting')
        : project.firstRunBlocker === 'open-in-uefn'
          ? 'First setup: open this project in UEFN'
          : 'First setup ready';
      item.append(setup);
    }
    item.addEventListener('click', async () => applyState(await window.uemDesktop.launcher.select(project.id)));
    list.append(item);
    if (focusedProjectId === project.id) item.focus();
  }
  if (matches.length === 0) {
    const empty = document.createElement('div');
    empty.className = 'empty';
    empty.textContent = query ? 'No projects match your search.' : 'No projects are available yet.';
    list.append(empty);
  }
  list.scrollTop = scrollTop;
  const selected = state.projects.find(project => project.id === state.selectedId);
  byId('continue').disabled = !selected || state.busy;
  byId('browse').disabled = state.busy;
  byId('selected-name').textContent = selected ? (selected.isActive ? `${selected.name} — active in UEFN` : selected.name) : 'Select a project to continue';
  byId('selected-path').textContent = selected ? (state.showcaseMode ? 'Example UEFN project' : selected.projectFile) : 'Choose an active, recent, discovered, or browsed UEFN project.';
  byId('python').textContent = selected?.pythonState === 'local-disabled'
    ? 'Python is enabled for this project. In UEFN, select Tools → Enable Python on this PC. UTM will retry automatically in the dashboard.'
    : selected
    ? selected.firstRunBlocker === 'python'
      ? 'First setup is blocked: enable Python Editor Scripting in this project before creating a managed catalog.'
      : selected.firstRunBlocker === 'open-in-uefn'
        ? 'First setup is blocked: open this exact project in UEFN so UTM can provision its native placeholder asset.'
        : !selected.utmInitialized
          ? 'First setup is ready. UTM will provision the native placeholder asset before saving managed Verse.'
          : selected.pythonEnabled
            ? 'Python Editor Scripting is enabled. Native asset changes are ready when this project is open in UEFN.'
            : 'Python Editor Scripting is disabled. Existing managed Verse can be reviewed; native asset changes require Python.'
    : '';
  byId('continue').textContent = state.busy ? 'Opening project…' : 'Open project in Transaction Manager';
}

function applyState(next) {
  if (!next || !Array.isArray(next.projects)) return;
  Object.assign(state, next);
  render();
}

function renderUpdate(next) {
  updateState = next;
  const panel = byId('update');
  const progress = byId('update-progress');
  const progressBar = progress?.firstElementChild;
  if (!next || next.status === 'idle' || (next.dismissed && next.status !== 'downloaded' && next.status !== 'downloading')) { panel.hidden = true; return; }
  panel.hidden = false;
  if (progress) progress.hidden = next.status !== 'downloading';
  if (progressBar) progressBar.style.width = `${next.progress ?? 0}%`;
  const title = byId('update-title');
  const detail = byId('update-detail');
  const action = byId('update-action');
  const later = byId('update-later');
  if (next.status === 'checking') { title.textContent = 'Checking for updates…'; detail.textContent = 'Current version ' + next.currentVersion; action.hidden = true; later.hidden = true; return; }
  if (next.status === 'up-to-date') { title.textContent = 'Transaction Manager is up to date'; detail.textContent = next.message ?? ('Current version ' + next.currentVersion); action.hidden = true; later.hidden = false; later.textContent = '×'; later.setAttribute('aria-label', 'Dismiss update status'); return; }
  if (next.status === 'error') { title.textContent = 'Update check unavailable'; detail.textContent = next.message ?? 'Transaction Manager is still ready to use.'; action.hidden = false; action.textContent = 'Try again'; later.hidden = false; later.textContent = '×'; later.setAttribute('aria-label', 'Dismiss update error'); return; }
  if (next.status === 'downloading') { title.textContent = 'Downloading the Transaction Manager update'; detail.textContent = (next.progress ?? 0) + '% complete'; action.hidden = true; later.hidden = true; return; }
  if (next.status === 'downloaded') { title.textContent = next.distributionMode === 'portable' ? 'Portable update is ready' : ('Transaction Manager ' + next.availableVersion + ' is ready'); detail.textContent = next.distributionMode === 'portable' ? 'Restart to update this portable copy in place.' : 'Restart Transaction Manager to install the downloaded update.'; action.hidden = false; action.textContent = next.distributionMode === 'portable' ? 'Restart & Update' : 'Restart & Install'; later.hidden = false; return; }
  title.textContent = 'Transaction Manager ' + next.availableVersion + ' is available';
  detail.textContent = (next.releaseName ?? next.availableVersion) + ' · Current version ' + next.currentVersion;
  action.hidden = false;
  action.textContent = 'Download Update';
  later.hidden = false;
}

byId('search').addEventListener('input', render);
byId('browse').addEventListener('click', async () => applyState(await window.uemDesktop.launcher.browse()));
byId('continue').addEventListener('click', async () => {
  if (!state.selectedId || state.busy) return;
  const result = await window.uemDesktop.launcher.confirm(state.selectedId);
  if (!result.success) applyState(await window.uemDesktop.launcher.getState());
});
for (const link of [byId('adept'), byId('discord')]) link.addEventListener('click', event => { event.preventDefault(); void window.uemDesktop.openExternal(event.currentTarget.href); });
byId('minimize').addEventListener('click', () => window.uemDesktop.window.action('minimize'));
byId('maximize').addEventListener('click', () => window.uemDesktop.window.action('toggle-maximize'));
byId('close').addEventListener('click', () => window.uemDesktop.window.action('close'));
byId('update-action').addEventListener('click', async () => {
  if (!updateState) return;
  if (updateState.status === 'available') await window.uemDesktop.update.download();
  else if (updateState.status === 'downloaded') await window.uemDesktop.update.install(false);
  else await window.uemDesktop.update.check();
  renderUpdate(await window.uemDesktop.update.getState());
});
byId('update-later').addEventListener('click', async () => renderUpdate(await window.uemDesktop.update.dismiss()));
window.uemDesktop.window.onState(windowState => {
  byId('maximize').innerHTML = windowState === 'maximized'
    ? '<svg viewBox="0 0 16 16"><path d="M6 3.25h6.75V10M10 6H3.25v6.75H10z"/></svg>'
    : '<svg viewBox="0 0 16 16"><rect x="3.25" y="3.25" width="9.5" height="9.5" rx=".5"/></svg>';
  byId('maximize').setAttribute('aria-label', windowState === 'maximized' ? 'Restore' : 'Maximize');
});
window.uemDesktop.launcher.onState(applyState);
window.uemDesktop.update.onState(renderUpdate);
window.uemDesktop.window.action('request-state');
void window.uemDesktop.launcher.getState().then(applyState);
void window.uemDesktop.update.getState().then(renderUpdate);
