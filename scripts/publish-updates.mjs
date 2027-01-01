import fs from 'node:fs/promises';
import path from 'node:path';
import crypto from 'node:crypto';
import { pathToFileURL } from 'node:url';
import { S3Client, GetObjectCommand, PutObjectCommand, CopyObjectCommand, DeleteObjectsCommand, ListObjectsV2Command } from '@aws-sdk/client-s3';
import { checkPromotionOrigin, pruneUpdates, readUpdatePair, releaseObjectNames, bridgeFullDownload, assertBridgeBlockmapAbsent } from './update-retention.mjs';
import { assertLegacyVersion } from './legacy-release-guard.mjs';

const DEFAULT_BUCKET = 'adept-software-updates';
const DEFAULT_PREFIX = 'uem/stable';
const DEFAULT_PUBLIC_URL = 'https://updates.adeptinteractive.net/';
const testRun = /^uem\/test\/[A-Za-z0-9_-]+\/?$/;

function assertChannel(args) {
  if (args.prefix === DEFAULT_PREFIX && args.bucket === DEFAULT_BUCKET) {
    assertLegacyVersion(args.version);
  } else if (!testRun.test(args.prefix)) {
    throw new Error('Expected the legacy stable channel or an isolated test run.');
  }
  releaseObjectNames(args.version);
}

function usage() {
  console.error('Usage: node scripts/publish-updates.mjs <stage|verify|promote|prune|delete-prefix> --version <version> [options]\nprune previews deletions by default; --apply true executes the verified cleanup.');
  console.error('Stable writes require --source-revision <commit>. Promotion also requires --github-installer-url and --github-portable-url for that tag.');
  process.exit(2);
}

function parseArgs(argv) {
  const [command, ...rest] = argv;
  if (!command || !['stage', 'verify', 'promote', 'prune', 'delete-prefix'].includes(command)) usage();
  const args = { command, bucket: DEFAULT_BUCKET, prefix: DEFAULT_PREFIX, publicUrl: DEFAULT_PUBLIC_URL, releaseDirectory: 'release' };
  const seen = new Set();
  for (let index = 0; index < rest.length; index += 1) {
    const key = rest[index];
    if (!key.startsWith('--') || index + 1 >= rest.length) usage();
    const name = key.slice(2).replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());
    if (!['version', 'bucket', 'prefix', 'publicUrl', 'releaseDirectory', 'githubInstallerUrl',
          'githubPortableUrl', 'sourceRevision', 'apply'].includes(name) || seen.has(name)) usage();
    seen.add(name);
    args[name] = rest[++index];
  }
  if (!args.version && command !== 'delete-prefix') usage();
  if (command !== 'delete-prefix') releaseObjectNames(args.version);
  if (args.apply !== undefined && !['true', 'false'].includes(args.apply)) usage();
  return args;
}

function requiredEnv(name) {
  const value = process.env[name];
  if (!value) throw new Error(`Missing required environment variable: ${name}`);
  return value;
}

function client() {
  const accountId = requiredEnv('CLOUDFLARE_ACCOUNT_ID');
  return new S3Client({
    region: 'auto',
    endpoint: `https://${accountId}.r2.cloudflarestorage.com`,
    credentials: {
      accessKeyId: requiredEnv('ADEPT_UPDATES_R2_ACCESS_KEY_ID'),
      secretAccessKey: requiredEnv('ADEPT_UPDATES_R2_SECRET_ACCESS_KEY'),
    },
  });
}

function objectKey(prefix, name) { return `${prefix.replace(/^\/+|\/+$/g, '')}/${name}`; }
function publicObjectUrl(publicUrl, key) { return new URL(key, publicUrl.endsWith('/') ? publicUrl : `${publicUrl}/`).toString(); }

async function releaseFiles(args) {
  const root = path.resolve(args.releaseDirectory);
  const installerName = `UEFN-Transaction-Manager-Setup-${args.version}.exe`;
  const blockmapName = `${installerName}.blockmap`;
  const manifestName = `${args.version}.yml`;
  const portableName = `UEFN-Transaction-Manager-${args.version}-Portable.zip`;
  const portableManifestName = `portable-${args.version}.json`;
  const entries = [
    { local: path.join(root, installerName), name: installerName, type: 'application/vnd.microsoft.portable-executable', cache: 'public, max-age=31536000, immutable' },
    { local: path.join(root, blockmapName), name: blockmapName, type: 'application/octet-stream', cache: 'public, max-age=31536000, immutable' },
    { local: path.join(root, 'latest.yml'), name: `manifests/${manifestName}`, type: 'text/yaml; charset=utf-8', cache: 'public, max-age=31536000, immutable' },
    { local: path.join(root, portableName), name: portableName, type: 'application/zip', cache: 'public, max-age=31536000, immutable' },
    { local: path.join(root, 'portable-latest.json'), name: `manifests/${portableManifestName}`, type: 'application/json; charset=utf-8', cache: 'public, max-age=31536000, immutable' },
  ];
  const allowed = new Set(releaseObjectNames(args.version));
  const selected = entries.filter(entry => allowed.has(entry.name));
  for (const entry of selected) entry.body = await fs.readFile(entry.local);
  return selected;
}

async function remoteVersionedFiles(args) {
  const names = releaseObjectNames(args.version);
  const entries = [];
  for (const name of names) {
    const response = await fetch(publicObjectUrl(args.publicUrl, objectKey(args.prefix, name)));
    if (response.status !== 200) throw new Error(`Public versioned object is unavailable: ${name} (${response.status})`);
    entries.push({ name, body: Buffer.from(await response.arrayBuffer()) });
  }
  return entries;
}

function sha256(body) { return crypto.createHash('sha256').update(body).digest('hex'); }

// Run this before the first write, even when invoked as a module. The public
// CDN may be serving a valid pair from the wrong commit or release.
export function validateVersioned(args, entries) {
  assertChannel(args);
  const names = releaseObjectNames(args.version);
  const byName = new Map(entries.map(entry => [entry.name, entry.body]));
  if (entries.length !== names.length || names.some(name => !Buffer.isBuffer(byName.get(name)) || !byName.get(name).length)) {
    throw new Error(`Expected exactly ${bridgeFullDownload(args.version) ? 'four' : 'five'} non-empty versioned UTM artifacts.`);
  }
  const installer = byName.get(`UEFN-Transaction-Manager-Setup-${args.version}.exe`);
  const yml = byName.get(`manifests/${args.version}.yml`);
  const archive = byName.get(`UEFN-Transaction-Manager-${args.version}-Portable.zip`);
  const json = byName.get(`manifests/portable-${args.version}.json`);
  const feeds = { 'latest.yml': yml, 'portable-latest.json': json };
  const { installed, portable } = readUpdatePair(args.version, feeds);
  const digest = crypto.createHash('sha512').update(installer).digest('base64');
  if (installed.sha512 !== digest || installed.files[0].sha512 !== digest || installed.files[0].size !== installer.length) {
    throw new Error('Installed update SHA-512 or size does not match the versioned installer.');
  }
  if (portable.sha256 !== sha256(archive) || portable.size !== archive.length) {
    throw new Error('Portable update SHA-256 or size does not match the versioned archive.');
  }
  if (typeof portable.sourceRevision !== 'string' || !/^[0-9a-f]{40}$/.test(portable.sourceRevision) ||
      (args.sourceRevision !== undefined && portable.sourceRevision !== args.sourceRevision)) {
    throw new Error('The portable source revision does not match the release.');
  }
  return feeds;
}

// Match the committed origin bytes before resuming an interrupted stage. A
// cached public response or a multipart ETag cannot prove object identity.
async function alreadyStaged(s3, args, entry) {
  const key = objectKey(args.prefix, entry.name);
  let existing;
  try {
    existing = await s3.send(new GetObjectCommand({ Bucket: args.bucket, Key: key }));
  } catch (error) {
    if (error?.name === 'NoSuchKey' && error.$metadata?.httpStatusCode === 404) return false;
    throw error;
  }
  const conflict = () => new Error(`Refusing to replace a different immutable update object: ${key}`);
  try {
    if (existing.ContentLength !== entry.body.length || existing.ContentType !== entry.type ||
        existing.CacheControl !== entry.cache) throw conflict();
    let pos = 0;
    for await (const chunk of existing.Body) {
      const end = pos + chunk.length;
      if (end > entry.body.length || !entry.body.subarray(pos, end).equals(chunk)) throw conflict();
      pos = end;
    }
    if (pos !== entry.body.length) throw conflict();
    return true;
  } finally {
    existing.Body?.destroy?.();
  }
}

export async function putVersioned(s3, args, entries, {log=console.log} = {}) {
  validateVersioned(args, entries);
  s3 ??= client();
  await assertBridgeBlockmapAbsent(s3, args);
  const pending = [];
  for (const entry of entries) {
    if (!(await alreadyStaged(s3, args, entry))) pending.push(entry);
  }
  for (const entry of pending) {
    const key = objectKey(args.prefix, entry.name);
    try {
      await s3.send(new PutObjectCommand({ Bucket: args.bucket, Key: key, Body: entry.body,
        ContentType: entry.type, CacheControl: entry.cache, IfNoneMatch: '*' }));
    } catch (error) {
      if (error?.$metadata?.httpStatusCode !== 412 || !(await alreadyStaged(s3, args, entry))) throw error;
      continue;
    }
    log(`Uploaded immutable object ${key} (${entry.body.length} bytes, sha256 ${sha256(entry.body)})`);
  }
}

async function headPublic(url) {
  const response = await fetch(url, { method: 'HEAD', redirect: 'manual' });
  return response;
}

async function verifyPublicObject(url, expectedBody, label, { range = false } = {}) {
  const head = await headPublic(url);
  if (head.status !== 200) throw new Error(`${label} public HEAD returned ${head.status}: ${url}`);
  const cacheControl = head.headers.get('cache-control') ?? '';
  const response = await fetch(url);
  if (response.status !== 200) throw new Error(`${label} public GET returned ${response.status}: ${url}`);
  const actual = Buffer.from(await response.arrayBuffer());
  if (sha256(actual) !== sha256(expectedBody) || actual.length !== expectedBody.length) throw new Error(`${label} public bytes do not match the staged object.`);
  console.log(`Verified public ${label}: 200, ${actual.length} bytes, sha256 ${sha256(actual)}, cache-control=${cacheControl || '(none)'}`);
  if (range) {
    const ranged = await fetch(url, { headers: { Range: 'bytes=0-15' } });
    if (ranged.status !== 206) throw new Error(`${label} does not support the required HTTP range request (status ${ranged.status}).`);
    console.log(`Verified public ${label} HTTP range support: 206.`);
  }
  return { head, body: actual };
}

async function verifyUnknown(publicUrl, prefix) {
  const url = publicObjectUrl(publicUrl, objectKey(prefix, `missing-${Date.now()}.yml`));
  const response = await fetch(url, { method: 'HEAD', redirect: 'manual' });
  if (response.status !== 404) throw new Error(`Unknown update object did not return 404: ${response.status}`);
  console.log('Verified unknown public update object returns 404.');
}

async function verifyVersioned(args, entries) {
  const feeds = validateVersioned(args, entries);
  for (const entry of entries) {
    const url = publicObjectUrl(args.publicUrl, objectKey(args.prefix, entry.name));
    await verifyPublicObject(url, entry.body, entry.name, { range: entry.name.endsWith('.exe') });
  }
  await verifyUnknown(args.publicUrl, args.prefix);
  if (bridgeFullDownload(args.version)) {
    const blockmap = `UEFN-Transaction-Manager-Setup-${args.version}.exe.blockmap`;
    const response = await fetch(publicObjectUrl(args.publicUrl, objectKey(args.prefix, blockmap)), { method: 'HEAD', redirect: 'manual', cache: 'no-store' });
    if (response.status !== 404) throw new Error('Compatibility bridge requires a missing differential blockmap before promotion.');
  }
  return feeds;
}

export async function promote(args, entries, s3) {
  assertChannel(args);
  if (args.prefix === DEFAULT_PREFIX && (!args.githubInstallerUrl || !args.githubPortableUrl || !args.sourceRevision)) {
    throw new Error('Stable promotion requires both tagged downloads and the source revision.');
  }
  const feeds = await verifyVersioned(args, entries);
  for (const [label, url, ext] of [['installer', args.githubInstallerUrl, '.exe'], ['portable', args.githubPortableUrl, '.zip']]) {
    if (!url) continue;
    const asset = entries.find(entry => entry.name.endsWith(ext));
    const response = await fetch(url);
    if (response.status !== 200) throw new Error(`GitHub human ${label} returned ${response.status}.`);
    if (sha256(Buffer.from(await response.arrayBuffer())) !== sha256(asset.body)) throw new Error(`GitHub ${label} does not match the staged bytes.`);
    console.log(`Verified GitHub human ${label} byte identity: sha256 ${sha256(asset.body)}`);
  }
  s3 ??= client();
  if (args.prefix === DEFAULT_PREFIX) await checkPromotionOrigin(s3, args, feeds);
  const sourceKey = objectKey(args.prefix, `manifests/${args.version}.yml`);
  const portableSourceKey = objectKey(args.prefix, `manifests/portable-${args.version}.json`);
  const latestKey = objectKey(args.prefix, 'latest.yml');
  const portableLatestKey = objectKey(args.prefix, 'portable-latest.json');
  await s3.send(new CopyObjectCommand({
    Bucket: args.bucket,
    CopySource: `${args.bucket}/${sourceKey}`,
    Key: latestKey,
    MetadataDirective: 'REPLACE',
    ContentType: 'text/yaml; charset=utf-8',
    CacheControl: 'no-store, no-cache, must-revalidate',
  }));
  console.log(`Promoted ${sourceKey} to ${latestKey} as the final mutable publication step.`);
  await s3.send(new CopyObjectCommand({
    Bucket: args.bucket,
    CopySource: `${args.bucket}/${portableSourceKey}`,
    Key: portableLatestKey,
    MetadataDirective: 'REPLACE',
    ContentType: 'application/json; charset=utf-8',
    CacheControl: 'no-store, no-cache, must-revalidate',
  }));
  console.log(`Promoted ${portableSourceKey} to ${portableLatestKey} as the final mutable publication step.`);
  const latest = await verifyPublicObject(publicObjectUrl(args.publicUrl, latestKey), feeds['latest.yml'], 'latest.yml');
  const cacheControl = latest.head.headers.get('cache-control') ?? '';
  if (!/no-store|no-cache|must-revalidate/i.test(cacheControl)) throw new Error(`latest.yml is missing no-cache policy: ${cacheControl}`);
  console.log(`Verified latest.yml mutable cache policy: ${cacheControl}`);
  const portableLatest = await verifyPublicObject(publicObjectUrl(args.publicUrl, portableLatestKey), feeds['portable-latest.json'], 'portable-latest.json');
  const portableCacheControl = portableLatest.head.headers.get('cache-control') ?? '';
  if (!/no-store|no-cache|must-revalidate/i.test(portableCacheControl)) throw new Error(`portable-latest.json is missing no-cache policy: ${portableCacheControl}`);
  console.log(`Verified portable-latest.json mutable cache policy: ${portableCacheControl}`);
  if (args.prefix === DEFAULT_PREFIX) await pruneUpdates(s3, args, feeds, { dryRun: false });
}

export async function deletePrefix(args, s3) {
  if (!testRun.test(args.prefix)) throw new Error('delete-prefix is restricted to uem/test/<unique-run-id>/ prefixes.');
  const boundary = args.prefix.replace(/\/?$/, '/');
  s3 ??= client();
  let continuationToken;
  const seen = new Set();
  do {
    const listed = await s3.send(new ListObjectsV2Command({ Bucket: args.bucket, Prefix: boundary, ContinuationToken: continuationToken }));
    if (listed.IsTruncated && (!listed.NextContinuationToken || seen.has(listed.NextContinuationToken))) {
      throw new Error('Incomplete test cleanup listing.');
    }
    seen.add(listed.NextContinuationToken);
    const objects = (listed.Contents ?? []).map(object => ({ Key: object.Key }));
    if (objects.some(object => !object.Key?.startsWith(boundary))) throw new Error('Test cleanup crossed its run boundary.');
    if (objects.length > 0) {
      const deleted = await s3.send(new DeleteObjectsCommand({ Bucket: args.bucket, Delete: { Objects: objects, Quiet: true } }));
      if (deleted.Errors?.length) throw new Error('Test cleanup did not delete every requested object.');
      console.log(`Deleted ${objects.length} test objects under ${args.prefix}.`);
    }
    continuationToken = listed.IsTruncated ? listed.NextContinuationToken : undefined;
  } while (continuationToken);
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.command === 'delete-prefix') await deletePrefix(args);
  else {
    assertChannel(args);
    if (args.command === 'stage' && args.prefix === DEFAULT_PREFIX && !args.sourceRevision) usage();
    const entries = args.command === 'stage' ? await releaseFiles(args) : await remoteVersionedFiles(args);
    if (args.command === 'stage') {
      await putVersioned(null, args, entries);
      await verifyVersioned(args, entries);
    } else if (args.command === 'verify') {
      await verifyVersioned(args, entries);
    } else if (args.command === 'promote') {
      await promote(args, entries);
    } else if (args.command === 'prune') {
      const feeds = await verifyVersioned(args, entries);
      await pruneUpdates(client(), args, feeds, { dryRun: args.apply !== 'true' });
    }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href) await main();
