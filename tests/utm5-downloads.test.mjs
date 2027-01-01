import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import test from 'node:test';

const root = resolve(import.meta.dirname, '..');
const load = name => readFileSync(join(root, name), 'utf8');
const lines = ['README.md', 'docs/UTM5-PREVIEW.md', 'docs/UPGRADING-UTM.md'];
const release = 'https://github.com/ADEPT-Interactive/UEFN-Transaction-Manager/releases/';
const stable = JSON.parse(load('version.json')).version;
const manual = JSON.parse(load('scripts/utm5-release/candidate.json')).version;

test('desktop guides distinguish the versioned manual downloads and the public menu copy', () => {
  for (const doc of lines) {
    const text = load(doc);
    assert.ok(text.includes(release + 'tag/v' + manual), doc);
    assert.doesNotMatch(text, /dev5-private|UEFN Transaction Manager 5 \(Private\)|private (preview|compatibility build)/i, doc);
  }
  const guide = load('docs/UTM5-PREVIEW.md');
  for (const suffix of ['Windows-x64.zip', 'Linux-x86_64.tar.xz']) {
    assert.ok(guide.includes('UEFN-Transaction-Manager-' + manual + '-' + suffix));
  }
  const id = /^LINUX_ID = '([^']+)'$/m.exec(load('scripts/utm5-release/manual.py'))?.[1];
  assert.equal(id, 'utm-studio-5');
  for (const command of ['python3 user-install.py install', 'python3 user-install.py repair',
    'python3 "$HOME/.local/opt/' + id + '/user-install.py" uninstall']) {
    assert.ok(guide.includes(command), command);
    assert.ok(load('scripts/utm5-release/manual/LINUX.md').replaceAll('{{NAME}}', id).includes(command));
  }
});

test('every current download is versioned and routes to the matching supported client', () => {
  for (const name of ['README.md', 'docs/UPGRADING-UTM.md']) {
    const links = [...load(name).matchAll(/https:\/\/github\.com\/ADEPT-Interactive\/UEFN-Transaction-Manager\/releases\/[^)"\s]*download\/[^)"\s]+/g)].map(m => m[0]);
    const expected = ['Installer.exe', 'Portable.zip'].map(file =>
      release + 'download/v' + stable + '/UEFN-Transaction-Manager-' + file);
    assert.deepEqual(links.sort(), expected.sort(), name);
    assert.ok(load(name).includes(release + 'tag/v' + stable));
  }
  for (const name of lines) {
    assert.doesNotMatch(load(name), /\/releases\/latest|file:\/\/|t3-thread:|libfile_|utm-source-[a-f0-9]/i);
  }
});

test('local guides and screenshots resolve in the checkout', () => {
  for (const doc of [...lines, 'next/launch/pass-review/workflow/README.md', 'scripts/utm5-release/README.md']) {
    for (const m of load(doc).matchAll(/\]\(([^)\s]+)\)|(?:href|srcset|src)="([^"]+)"/g)) {
      const path = m[1] || m[2];
      if (/^https:\/\//.test(path)) continue;
      const [name, id] = path.split('#');
      const file = name ? resolve(root, dirname(doc), name) : resolve(root, doc);
      assert.ok(!relative(root, file).startsWith('..') && existsSync(file), doc + ' → ' + path);
      if (id) {
        const headings = [...readFileSync(file, 'utf8').matchAll(/^#+ (.+)$/gm)].map(x =>
          x[1].trim().toLowerCase().replace(/[^\p{Letter}\p{Number} _-]/gu, '').replaceAll(' ', '-'));
        assert.ok(headings.includes(id), doc + ' → ' + path);
      }
    }
  }
});

test('actual preview screenshots match the reviewed bytes and dimensions', () => {
  const dir = 'docs/assets/utm5/';
  const data = JSON.parse(load(dir + 'captures.json'));
  assert.equal(Object.keys(data.images).length, 3);
  for (const [file, info] of Object.entries(data.images)) {
    const body = readFileSync(join(root, dir, file));
    assert.equal(createHash('sha256').update(body).digest('hex'), info.sha256);
    assert.equal(body.readUInt32BE(16), info.width);
    assert.equal(body.readUInt32BE(20), info.height);
    assert.ok(load('README.md').includes(dir + file));
  }
});
