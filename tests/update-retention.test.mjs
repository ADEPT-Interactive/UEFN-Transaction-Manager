import test from 'node:test';
import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import { planRetention, pruneUpdates, releaseObjectNames, assertBridgeBlockmapAbsent } from '../scripts/update-retention.mjs';
import { deletePrefix, promote, putVersioned, validateVersioned } from '../scripts/publish-updates.mjs';
import { Readable } from 'node:stream';
import { S3Client, PutObjectCommand } from '@aws-sdk/client-s3';

const args = { bucket: 'adept-software-updates', prefix: 'uem/stable', version: '4.4.1', publicUrl: 'https://updates.example/' };
const installer = releaseObjectNames(args.version)[0];
const filename = releaseObjectNames(args.version)[3];
const exe = Buffer.from('installer');
const zip = Buffer.from('portable');
const sha512 = crypto.createHash('sha512').update(exe).digest('base64');
const sourceRevision = 'f'.repeat(40);
const feeds = {
  'latest.yml': Buffer.from(`version: 4.4.1\nfiles:\n  - url: ${installer}\n    sha512: ${sha512}\n    size: ${exe.length}\npath: ${installer}\nsha512: ${sha512}\n`),
  'portable-latest.json': Buffer.from(JSON.stringify({ version: args.version, filename, path: filename, sourceRevision,
    size: zip.length, sha256: crypto.createHash('sha256').update(zip).digest('hex') })),
};
const entries = releaseObjectNames(args.version).map((name, i) => ({
  name, body: [exe, Buffer.from('blockmap'), feeds['latest.yml'], zip, feeds['portable-latest.json']][i],
}));
const object = (name, Size = 100) => ({ Key: `uem/stable/${name}`, Size });
const older = releaseObjectNames('4.4.0').map(name => object(name));
const quiet = { log() {} };

// Offline origin only. No client, credentials, bucket or fetch.
function immutableOrigin({ initial = [], beforePut, failGet } = {}) {
  const items = new Map(initial.map(row => [row.name, row]));
  const writes = [];
  const reads = [];
  function failure(name, code) {
    return Object.assign(new Error(name), { name, $metadata: { httpStatusCode: code } });
  }
  return {
    items, writes, reads,
    async send(command) {
      const { Key, Body, ContentType, CacheControl, Bucket, IfNoneMatch } = command.input;
      assert.equal(Bucket, args.bucket);
      assert.ok(Key.startsWith(args.prefix + '/'));
      const name = Key.slice(args.prefix.length + 1);
      assert.ok(releaseObjectNames(args.version).includes(name));
      if (command.constructor.name === 'GetObjectCommand') {
        reads.push(name);
        if (failGet) throw failure(...failGet);
        const found = items.get(name);
        if (!found) throw failure('NoSuchKey', 404);
        return { ContentLength: found.body.length, ContentType: found.type, CacheControl: found.cache,
          Body: Readable.from([found.body.subarray(0, 2), found.body.subarray(2, found.end)]) };
      }
      assert.equal(command.constructor.name, 'PutObjectCommand');
      assert.equal(IfNoneMatch, '*');
      assert.equal(new Set(reads).size, 5);
      beforePut?.(items, name);
      if (items.has(name)) throw failure('PreconditionFailed', 412);
      items.set(name, { name, body: Body, type: ContentType, cache: CacheControl });
      writes.push(name);
      return {};
    },
  };
}

const versioned = entries.map(entry => ({ ...entry, type: 'application/octet-stream', cache: 'public, immutable' }));

test('the locked SDK actually serializes the create-only condition before signing or sending', async () => {
  const client = new S3Client({
    region: 'auto', forcePathStyle: true, endpoint: 'https://fixture.invalid',
    credentials: { accessKeyId: 'offline', secretAccessKey: 'offline' },
    signer: { sign() { assert.fail('Unexpected signing'); } },
    requestHandler: { handle() { assert.fail('Unexpected network request'); } },
  });
  let observed = false;
  client.middlewareStack.add(() => async ({request}) => {
    assert.equal(request.headers['if-none-match'], '*');
    observed = true;
    return {output: {$metadata: {httpStatusCode: 200}}};
  }, {step: 'build', name: 'observeOnly', priority: 'high'});
  try {
    await client.send(new PutObjectCommand({Bucket:'unused', Key:'unused', Body:Buffer.from('x'), IfNoneMatch:'*'}));
    assert.ok(observed);
  } finally {
    client.destroy();
  }
});

test('an interrupted immutable stage completes without replacing any existing object', async () => {
  const origin = immutableOrigin({ initial: versioned.slice(0, 3) });
  await putVersioned(origin, args, versioned, quiet);
  assert.deepEqual(origin.writes, versioned.slice(3).map(row => row.name));
  await putVersioned(origin, args, versioned, quiet);
  assert.equal(origin.writes.length, 2);
  assert.deepEqual([...origin.items.values()], versioned);
});

test('a conflict even at the last object or an unverified origin stops staging before writes', async () => {
  const final = versioned.at(-1);
  for (const change of [{ body:Buffer.alloc(final.body.length) }, { body:Buffer.alloc(0) },
                        { type:'text/plain' }, { cache:'no-store' }, { end:6 }]) {
    const origin=immutableOrigin({ initial:[{...final, ...change}] });
    await assert.rejects(putVersioned(origin,args,versioned), /different immutable/);
    assert.deepEqual(origin.writes, []);
  }
  for (const failGet of [['NoSuchBucket',404],['AccessDenied',403],['Timeout',504],['NoSuchKey',403]]) {
    const origin = immutableOrigin({ failGet });
    await assert.rejects(putVersioned(origin,args,versioned), {name:failGet[0]});
    assert.deepEqual(origin.writes, []);
  }
  const origin=immutableOrigin();
  await assert.rejects(putVersioned(origin,{...args,version:'5.0.0'},versioned), /4\.x/);
  assert.deepEqual(origin.reads, []);
});

test('a concurrent writer is never overwritten, even after an empty preflight', async () => {
  for (const same of [false,true]) {
    const first=versioned[0];
    const winner=same ? first : {...first,body:Buffer.from('different')};
    const origin=immutableOrigin({beforePut(items,name){ if(name===first.name) items.set(name,winner); }});
    if (same) {
      await putVersioned(origin,args,versioned,quiet);
      assert.equal(origin.writes.length,4);
    } else {
      await assert.rejects(putVersioned(origin,args,versioned), /different immutable/);
      assert.equal(origin.writes.length,0);
    }
    assert.equal(origin.items.get(first.name),winner);
  }
});

function fakeS3({ pages = [{ Contents: older }], getFeed = name => feeds[name], failHead = false, errors = [], failList = false } = {}) {
  const calls = [];
  let pageIndex = 0;
  return {
    calls,
    async send(command) {
      const name = command.constructor.name;
      calls.push({ name, input: command.input });
      if (name === 'GetObjectCommand') {
        const body = getFeed(command.input.Key.split('/').at(-1), calls);
        if (!body) throw new Error('missing feed');
        return { Body: { transformToByteArray: async () => body } };
      }
      if (name === 'HeadObjectCommand') {
        if (failHead) throw new Error('missing current payload');
        return {};
      }
      if (name === 'ListObjectsV2Command') {
        if (failList) throw new Error('list denied');
        return pages[pageIndex++];
      }
      if (name === 'DeleteObjectsCommand') return { Errors: errors };
      if (name === 'CopyObjectCommand') return {};
      throw new Error(`Unexpected ${name}`);
    },
  };
}
const deletes = s3 => s3.calls.filter(call => call.name === 'DeleteObjectsCommand');

test('only recognized older release objects are pruned, using numeric version ordering', () => {
  const old = ['4.0.1', '4.3.10', '3.20.30'].flatMap(v => releaseObjectNames(v).map(name => object(name)));
  const preserved = ['4.4.1', '4.4.2', '4.10.0', '5.0.0'].flatMap(v => releaseObjectNames(v).map(name => object(name)));
  preserved.push(...['latest.yml', 'portable-latest.json', 'notes.txt', 'manifests/latest.yml',
    'manifests/4.3.0-beta.yml', 'UEFN-Transaction-Manager-Setup-04.3.0.exe',
    'subdir/UEFN-Transaction-Manager-Setup-4.0.1.exe', 'UEFN-Transaction-Manager-Installer.exe'].map(name => object(name)));
  preserved.push({ Key: 'uem/stable-other/UEFN-Transaction-Manager-Setup-4.0.1.exe' },
    { Key: 'uem/beta/UEFN-Transaction-Manager-Setup-4.0.1.exe' }, { Key: 'other/stable/manifests/4.0.1.yml' });
  assert.deepEqual(planRetention([...old, ...preserved], args), old);
});

test('dry run lists all pages without deleting and reports reclaimed bytes', async () => {
  const s3 = fakeS3({ pages: [{ Contents: older.slice(0, 2), IsTruncated: true, NextContinuationToken: 'next' }, { Contents: older.slice(2) }] });
  assert.deepEqual(await pruneUpdates(s3, args, feeds, quiet), { objects: 5, bytes: 500, dryRun: true });
  assert.equal(deletes(s3).length, 0);
  const lists = s3.calls.filter(call => call.name === 'ListObjectsV2Command');
  assert.equal(lists[0].input.Prefix, 'uem/stable/');
  assert.equal(lists[1].input.ContinuationToken, 'next');
});

test('applied cleanup deletes only obsolete files and is idempotent', async () => {
  const s3 = fakeS3({ pages: [{ Contents: [...older, ...releaseObjectNames('4.4.2').map(name => object(name))] }, { Contents: [] }] });
  assert.equal((await pruneUpdates(s3, args, feeds, { ...quiet, dryRun: false })).objects, 5);
  assert.deepEqual(deletes(s3)[0].input.Delete.Objects, older.map(({ Key }) => ({ Key })));
  assert.equal((await pruneUpdates(s3, args, feeds, { ...quiet, dryRun: false })).objects, 0);
  assert.equal(deletes(s3).length, 1);
});

test('deletes are split into API batches of at most 1000 after complete listing', async () => {
  const objects = Array.from({ length: 1005 }, (_, i) => object(`manifests/1.0.${i}.yml`));
  const s3 = fakeS3({ pages: [{ Contents: objects.slice(0, 1000), IsTruncated: true, NextContinuationToken: 'next' }, { Contents: objects.slice(1000) }] });
  await pruneUpdates(s3, args, feeds, { ...quiet, dryRun: false });
  assert.deepEqual(deletes(s3).map(call => call.input.Delete.Objects.length), [1000, 5]);
  assert.ok(s3.calls.findIndex(call => call.name === 'DeleteObjectsCommand') > s3.calls.findLastIndex(call => call.name === 'ListObjectsV2Command'));
});

for (const [label, options] of [
  ['missing feed', { getFeed: () => undefined }],
  ['split installer and portable versions', { getFeed: name => name === 'latest.yml' ? feeds[name] : Buffer.from('{}') }],
  ['missing current payload', { failHead: true }],
  ['failed listing', { failList: true }],
  ['truncated listing without cursor', { pages: [{ Contents: older, IsTruncated: true }] }],
  ['repeated listing cursor', { pages: [{ IsTruncated: true, NextContinuationToken: 'same' }, { IsTruncated: true, NextContinuationToken: 'same' }] }],
  ['feed changes during listing', { getFeed: (name, calls) => calls.some(call => call.name === 'ListObjectsV2Command') ? Buffer.from('changed') : feeds[name] }],
]) {
  test(`${label} aborts without deletion`, async () => {
    const s3 = fakeS3(options);
    await assert.rejects(pruneUpdates(s3, args, feeds, { ...quiet, dryRun: false }));
    assert.equal(deletes(s3).length, 0);
  });
}

test('per-object delete failures fail cleanup instead of reporting success', async () => {
  const s3 = fakeS3({ errors: [{ Key: older[0].Key, Code: 'AccessDenied' }] });
  await assert.rejects(pruneUpdates(s3, args, feeds, { ...quiet, dryRun: false }), /AccessDenied/);
});

test('bucket, prefix, and version guards reject before remote operations', async () => {
  for (const overrides of [{ bucket: 'other' }, { prefix: 'uem' }, { prefix: 'uem/stable/' }, { prefix: 'uem/test/run' }, { version: '4.4.1-beta' }, { version: '../4.4.1' }]) {
    const s3 = fakeS3();
    await assert.rejects(pruneUpdates(s3, { ...args, ...overrides }, feeds));
    assert.equal(s3.calls.length, 0);
  }
});

test('feed references to another payload fail closed', async () => {
  const s3 = fakeS3();
  const unsafe = { ...feeds, 'latest.yml': Buffer.from('version: 4.4.1\npath: UEFN-Transaction-Manager-Setup-4.4.0.exe\n') };
  await assert.rejects(pruneUpdates(s3, args, unsafe), /must reference only/);
  assert.equal(s3.calls.length, 0);
});

test('direct stable calls never promote or use a 5.x version as the retention boundary', async () => {
  const savedFetch = globalThis.fetch;
  let requests = 0;
  globalThis.fetch = async () => { ++requests; throw new Error('unexpected request'); };
  try {
    for (const version of ['3.9.9', '5.0.0', '5.0.1', '4.4.1-bridge']) {
      const bad = { ...args, version };
      const s3 = fakeS3();
      assert.throws(() => planRetention(older, bad), /stable 4\.x/);
      await assert.rejects(promote(bad, entries, s3), /stable 4\.x/);
      await assert.rejects(pruneUpdates(s3, bad, feeds, { ...quiet, dryRun: false }), /stable 4\.x/);
      assert.equal(s3.calls.length, 0);
    }
    for (const prefix of ['uem/stable/', 'uem/test/../stable', 'uem/test/a/b', '/uem/stable']) {
      await assert.rejects(promote({ ...args, prefix }, entries, fakeS3()), /channel/);
    }
    assert.equal(requests, 0);
  } finally {
    globalThis.fetch = savedFetch;
  }
});

test('both parsed manifests bind exact names, payloads and source before upload or promotion', () => {
  const check = batch => validateVersioned({ ...args, sourceRevision }, batch);
  assert.deepEqual(check(entries.toReversed()), feeds);
  assert.throws(() => check(entries.slice(1)));
  assert.throws(() => check([...entries, entries[0]]));
  assert.throws(() => check([entries[1], ...entries.slice(1)]));
  function replace(i, body) {
    return entries.map((item, j) => i === j ? { ...item, body: Buffer.from(body) } : item);
  }
  assert.throws(() => check(replace(0, 'impostor!')), /SHA-512/);
  assert.throws(() => check(replace(1, '')), /five/);
  assert.throws(() => check(replace(3, 'portablE')), /SHA-256/);
  const manifest = feeds['latest.yml'].toString();
  for (const bad of [
    manifest.replace('4.4.1', '4.4.10'),
    manifest.replace('version: 4.4.1', '# version: 4.4.1\nversion: 5.0.0'),
    manifest.replace('url: ', 'url: wrong.exe # '),
    manifest.replace('path: ', 'path: wrong.exe # '),
    manifest.replace('path: ', '  - {url: wrong.exe}\npath: '),
    manifest.replace(sha512, 'other'),
    manifest.replace('\nsha512: ', '\nsha512: wrong # '),
    manifest.replace('size: ', 'size: 2 # '),
    manifest + 'version: 5.0.0\n',
    manifest + 'packages: {x64: {path: another.exe}}\n',
  ]) assert.throws(() => check(replace(2, bad)));
  const metadata = JSON.parse(feeds['portable-latest.json']);
  for (const change of [{ version: '5.0.0' }, { filename: 'other' }, { path: '../outside.zip' },
                         { size: String(zip.length) }, { sha256: 'abc' }, { sourceRevision: 'e'.repeat(40) },
                         { sourceRevision: null }, { sourceRevision: [sourceRevision] }]) {
    assert.throws(() => check(replace(4, JSON.stringify({ ...metadata, ...change }))));
  }
});

test('test cleanup is confined to one exact run and will not delete a similar prefix', async () => {
  const own = { Key: 'uem/test/run/archive.zip' };
  for (const prefix of ['uem/test/run', 'uem/test/run/']) {
    const ok = fakeS3({ pages: [{ Contents: [own] }] });
    await deletePrefix({ ...args, prefix }, ok);
    assert.equal(ok.calls[0].input.Prefix, 'uem/test/run/');
    assert.deepEqual(deletes(ok)[0].input.Delete.Objects, [own]);
    const mixed = fakeS3({ pages: [{ Contents: [own, { Key: 'uem/test/run2/archive.zip' }] }] });
    await assert.rejects(deletePrefix({ ...args, prefix }, mixed), /boundary/);
    assert.equal(deletes(mixed).length, 0);
  }
  for (const prefix of ['uem/stable', 'uem/test/', 'uem/test/../stable', 'uem/test/a/b', 'uem/test/run//']) {
    const s3 = fakeS3();
    await assert.rejects(deletePrefix({ ...args, prefix }, s3), /restricted/);
    assert.equal(s3.calls.length, 0);
  }
});

test('promotion prunes only after both mutable feeds pass public verification', async () => {
  const expected = feeds;
  const tagged = { ...args, sourceRevision, githubInstallerUrl: 'https://updates.example/human.exe', githubPortableUrl: 'https://updates.example/human.zip' };
  const savedFetch = globalThis.fetch;
  const savedLog = console.log;
  console.log = () => {};
  try {
    const stale = ['origin-yml', 'origin-json', 'newer-live', 'other-live', 'other-major'];
    for (const failure of ['versioned', 'github', 'portable', ...stale, 'installer-copy', 'portable-copy', 'latest.yml', 'portable-latest.json', 'cache', null]) {
      const s3 = fakeS3({ getFeed(name, calls) {
        if (name === '4.4.1.yml') return failure === 'origin-yml' ? Buffer.from('stale') : feeds['latest.yml'];
        if (name === 'portable-4.4.1.json') return failure === 'origin-json' ? Buffer.from('stale') : feeds['portable-latest.json'];
        if (calls.some(call => call.name === 'CopyObjectCommand')) return expected[name];
        if (name === 'latest.yml') return Buffer.from('version: ' + (failure === 'other-major' ? '5.0.0' : '4.4.0') + '\n');
        if (failure === 'other-live') return Buffer.from('{"version":"4.4.1","path":"repair.zip"}');
        return failure === 'newer-live' ? Buffer.from('{"version":"4.10.0"}') : feeds[name];
      } });
      const send = s3.send.bind(s3);
      s3.send = async command => {
        if (command.constructor.name === 'CopyObjectCommand'
            && ((failure === 'installer-copy' && command.input.Key.endsWith('/latest.yml'))
              || (failure === 'portable-copy' && command.input.Key.endsWith('/portable-latest.json')))) {
          throw new Error('promotion copy failed');
        }
        return send(command);
      };
      const verified = new Set();
      globalThis.fetch = async (url, options = {}) => {
        const name = new URL(url).pathname.replace('/uem/stable/', '');
        if (name.startsWith('missing-')) return new Response(null, { status: 404 });
        if (new URL(url).pathname === '/human.exe') return new Response(failure === 'github' ? 'different installer' : exe);
        if (new URL(url).pathname === '/human.zip') return new Response(failure === 'portable' ? 'different archive' : zip);
        const body = expected[name] ?? entries.find(entry => entry.name === name)?.body;
        if (!body) throw new Error(`Unexpected URL ${url}`);
        if ((failure === 'versioned' && name === installer) || failure === name) return new Response(null, { status: 503 });
        const mutable = name in expected;
        const cache = mutable && failure !== 'cache' ? 'no-store, no-cache, must-revalidate' : 'public, max-age=31536000, immutable';
        if (mutable && !options.method) verified.add(name);
        return new Response(options.method === 'HEAD' ? null : body, { status: options.headers?.Range ? 206 : 200, headers: { 'cache-control': cache } });
      };
      if (failure) {
        await assert.rejects(promote(tagged, entries, s3));
        if (['versioned', 'github', 'portable'].includes(failure)) assert.equal(s3.calls.length, 0);
        if (stale.includes(failure)) {
          assert.ok(s3.calls.length >= 1, failure);
          assert.ok(s3.calls.every(call => call.name === 'GetObjectCommand'), failure);
        }
        assert.equal(deletes(s3).length, 0, failure);
        assert.equal(s3.calls.filter(call => call.name === 'ListObjectsV2Command').length, 0, failure);
      } else {
        await promote(tagged, entries, s3);
        assert.deepEqual([...verified].sort(), ['latest.yml', 'portable-latest.json']);
        assert.equal(s3.calls.filter(call => call.name === 'CopyObjectCommand').length, 2);
        assert.equal(deletes(s3).length, 1);
      }
    }
  } finally {
    globalThis.fetch = savedFetch;
    console.log = savedLog;
  }
});

test('4.7.0 bridge requires full verified download and retains pre-bridge fallback', async () => {
  const bridge = {...args, version:'4.7.0', sourceRevision}
  const names = releaseObjectNames(bridge.version)
  assert.equal(names.length,4)
  assert.ok(!names.some(n=>n.endsWith('.blockmap')))
  const installedName=names.find(n=>n.endsWith('.exe'))
  const portableName=names.find(n=>n.endsWith('.zip'))
  const input = [
    {name:installedName,body:exe},
    {name:names.find(n=>n.endsWith('.yml')),body:Buffer.from(`version: 4.7.0
files:
  - url: ${installedName}
    sha512: ${sha512}
    size: ${exe.length}
path: ${installedName}
sha512: ${sha512}
`)},
    {name:portableName,body:zip},
    {name:names.find(n=>n.endsWith('.json')),body:Buffer.from(JSON.stringify({version:'4.7.0',filename:portableName,path:portableName,sourceRevision,size:zip.length,sha256:crypto.createHash('sha256').update(zip).digest('hex')}))}
  ]
  assert.ok(validateVersioned(bridge,input))
  assert.throws(()=>validateVersioned(bridge,[...input,{name:installedName+'.blockmap',body:Buffer.from('not allowed')}]), /four/)
  const fallback=releaseObjectNames('4.6.1').map(name=>object(name))
  const bridgeObjects=names.map(name=>object(name))
  assert.deepEqual(planRetention([...fallback,...bridgeObjects],bridge),[])
  assert.deepEqual(planRetention([...fallback,...bridgeObjects],{...bridge,version:'4.7.1'}),[])
  const probes=[]
  const absent={async send(cmd){probes.push(cmd.input.Key);throw Object.assign(Error('not found'),{name:'NotFound',$metadata:{httpStatusCode:404}})}}
  await assertBridgeBlockmapAbsent(absent,bridge)
  assert.deepEqual(probes,[`uem/stable/${installedName}.blockmap`])
  await assert.rejects(assertBridgeBlockmapAbsent({async send(){return {}}},bridge),/already exists/)
  await assert.rejects(assertBridgeBlockmapAbsent({async send(){throw Object.assign(Error('denied'),{name:'AccessDenied',$metadata:{httpStatusCode:403}})}},bridge),/denied/)
})
