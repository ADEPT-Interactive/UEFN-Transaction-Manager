import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { assertLegacyTag, assertLegacyVersion } from '../scripts/legacy-release-guard.mjs';

const read = file => readFileSync(new URL('../' + file, import.meta.url), 'utf8');
const current = JSON.parse(read('version.json')).version;
const tag = 'v' + current;
const script = fileURLToPath(new URL('../scripts/legacy-release-guard.mjs', import.meta.url));

test('stage and promote require one exact stable 4.x identity', () => {
  assert.equal(assertLegacyTag(tag), current);
  for (let i = 0; i < 4; ++i) {
    const pins = Array(4).fill(current);
    pins[i] = '5.0.0';
    assert.throws(() => assertLegacyTag(tag, pins));
  }
  for (const version of ['5.0.0', '5.0.0-dev.5', '3.9.9', '4.6.1+changed', '4.6.1-rc.0',
                         '4.06.1', '4.6.01', 'v4.6.1', '', undefined, '..', '4.6.1\n']) {
    assert.throws(() => assertLegacyVersion(version));
    assert.throws(() => assertLegacyTag('v' + version, Array(4).fill(version)));
  }
  assert.throws(() => assertLegacyTag(current));
});

test('guard entry point checks a real tag ref, rejects a branch and cross-channel prune', () => {
  function run(action, input, ref, type = 'tag') {
    const p = spawnSync(process.execPath, [script, action, input], {
      env: {GITHUB_REF_TYPE: type, GITHUB_REF_NAME: ref, SystemRoot: process.env.SystemRoot},
      timeout: 10000, encoding: 'utf8'
    });
    assert.ifError(p.error);
    return p.status;
  }
  assert.equal(run('tag', tag, tag), 0);
  assert.notEqual(run('tag', tag, tag, 'branch'), 0);
  assert.notEqual(run('tag', tag, 'v5.0.0'), 0);
  assert.equal(run('prune', current, 'main', 'branch'), 0);
  assert.notEqual(run('prune', '5.0.0', 'main', 'branch'), 0);
});

test('each publisher stops before installing dependencies or reading credentials', () => {
  for (const [workflow, command] of [['release', 'stage'], ['promote-update', 'promote'], ['prune-updates', 'prune']]) {
    const yaml = read('.github/workflows/' + workflow + '.yml');
    const guard = yaml.indexOf('node scripts/legacy-release-guard.mjs ' + (command === 'prune' ? 'prune' : 'tag'));
    assert.ok(guard > 0 && guard < yaml.indexOf('npm ci') && guard < yaml.indexOf('secrets.') &&
              guard < yaml.indexOf('node scripts/publish-updates.mjs ' + command));
    if (command === 'stage') assert.match(yaml, /tags:\s+- 'v4\.\*\.\*'/);
    if (command === 'promote') assert.match(yaml, /startsWith\(github\.event\.release\.tag_name, 'v4\.'\)/);
  }
  const main = read('scripts/publish-updates.mjs').split('async function main()')[1];
  const workflow = read('.github/workflows/release.yml');
  const stop = workflow.indexOf('$tags -contains $env:GITHUB_REF_NAME');
  assert.ok(stop > 0 && stop < workflow.indexOf('npm ci') && stop < workflow.indexOf('ADEPT_UPDATES_R2_ACCESS_KEY_ID'));
  assert.ok(workflow.indexOf('gh api --paginate') > 0 && workflow.indexOf('Cannot verify existing public releases.') > 0 &&
            workflow.indexOf('Cannot verify existing public releases.') < stop);
  assert.ok(main.indexOf('assertChannel(args)') > 0 &&
            main.indexOf('assertChannel(args)') < main.indexOf('remoteVersionedFiles(args)'));
  const stage = read('scripts/publish-updates.mjs').split('export async function putVersioned')[1].split('async function headPublic')[0];
  assert.ok(main.includes('await putVersioned(null, args, entries)'));
  assert.ok(stage.indexOf('validateVersioned(args, entries)') > 0 && stage.indexOf('s3 ??= client()') > stage.indexOf('validateVersioned(args, entries)'));
  for (const workflow of ['release', 'promote-update']) {
    assert.match(read('.github/workflows/' + workflow + '.yml'), /--source-revision .*git rev-parse HEAD/);
  }
  const promotion = read('.github/workflows/promote-update.yml');
  assert.doesNotMatch(promotion, /releases\/latest/);
  assert.match(promotion, /releases\/download\/\$GITHUB_REF_NAME/);
  assert.match(promotion, /--github-portable-url .*Portable\.zip/);
});
