import { GetObjectCommand, HeadObjectCommand, ListObjectsV2Command, DeleteObjectsCommand } from '@aws-sdk/client-s3';
import { createRequire } from 'node:module';
import { assertLegacyVersion } from './legacy-release-guard.mjs';

// Use the parser and options the locked legacy Electron client actually uses.
const { load } = createRequire(import.meta.resolve('electron-updater'))('js-yaml');

const VERSION = '(0|[1-9]\\d*)\\.(0|[1-9]\\d*)\\.(0|[1-9]\\d*)';
const versionPattern = new RegExp(`^${VERSION}$`);
const managedPatterns = [
  new RegExp(`^UEFN-Transaction-Manager-Setup-(${VERSION})\\.exe(?:\\.blockmap)?$`),
  new RegExp(`^UEFN-Transaction-Manager-(${VERSION})-Portable\\.zip$`),
  new RegExp(`^manifests/(${VERSION})\\.yml$`),
  new RegExp(`^manifests/portable-(${VERSION})\\.json$`),
];

function isOlder(version, current) {
  const a = version.split('.').map(BigInt);
  const b = current.split('.').map(BigInt);
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return a[i] < b[i];
  }
  return false;
}

// The compatibility bridge has been designed for verified full downloads;
// previous legacy releases and their existing blockmap contracts are unchanged.
export function bridgeFullDownload(version) { return version === '4.7.0'; }

export function releaseObjectNames(version) {
  if (!versionPattern.test(version)) throw new Error('Retention requires a stable major.minor.patch version.');
  const installer = `UEFN-Transaction-Manager-Setup-${version}.exe`;
  return [installer, ...(bridgeFullDownload(version) ? [] : [`${installer}.blockmap`]), `manifests/${version}.yml`,
    `UEFN-Transaction-Manager-${version}-Portable.zip`, `manifests/portable-${version}.json`];
}

export function planRetention(objects, { prefix, version }) {
  if (prefix !== 'uem/stable') throw new Error('Retention is restricted to the exact uem/stable prefix.');
  assertLegacyVersion(version);
  const boundary = `${prefix}/`;
  return objects.filter(object => {
    if (!object.Key?.startsWith(boundary)) return false;
    const name = object.Key.slice(boundary.length);
    const match = managedPatterns.map(pattern => name.match(pattern)).find(Boolean);
    if (!match || !isOlder(match[1], version)) return false;
    // Retain the last pre-bridge release and all bridge-era releases indefinitely.
    // They are separately verified fallbacks for existing clients.
    if (!isOlder(version, '4.7.0') &&
        (match[1] === '4.6.1' || !isOlder(match[1], '4.7.0'))) return false;
    return true;
  });
}

export function readUpdatePair(version, feeds) {
  if (!versionPattern.test(version)) throw new Error('Update pair requires a stable major.minor.patch version.');
  const name = `UEFN-Transaction-Manager-Setup-${version}.exe`;
  const zip = `UEFN-Transaction-Manager-${version}-Portable.zip`;
  const installed = load(feeds['latest.yml']?.toString('utf8') ?? '');
  const portable = JSON.parse(feeds['portable-latest.json']?.toString('utf8') ?? 'null');
  if (installed?.version !== version || installed.path !== name ||
      !Array.isArray(installed.files) || installed.files.length !== 1 ||
      installed.files[0]?.url !== name || installed.packages != null ||
      portable?.version !== version || portable.filename !== zip || portable.path !== zip) {
    throw new Error('Verified feeds must reference only the requested release.');
  }
  return { installed, portable };
}

async function originBytes(s3, args, name) {
  const result = await s3.send(new GetObjectCommand({ Bucket: args.bucket, Key: `${args.prefix}/${name}` }));
  return Buffer.from(await result.Body.transformToByteArray());
}

export async function assertBridgeBlockmapAbsent(s3, args) {
  if (!bridgeFullDownload(args.version)) return;
  const name = `UEFN-Transaction-Manager-Setup-${args.version}.exe.blockmap`;
  try {
    await s3.send(new HeadObjectCommand({ Bucket: args.bucket, Key: `${args.prefix}/${name}` }));
  } catch (error) {
    if (error?.$metadata?.httpStatusCode === 404 && ['NotFound', 'NoSuchKey'].includes(error.name)) return;
    throw error;
  }
  throw new Error('Production compatibility bridge differential blockmap already exists; stop without publishing.');
}

// A cached manifest and a versioned GitHub alias can both be valid while the
// source of the copy has changed or a later release is already live.
export async function checkPromotionOrigin(s3, args, feeds) {
  assertLegacyVersion(args.version);
  await assertBridgeBlockmapAbsent(s3, args);
  for (const [name, source, parse] of [
    ['latest.yml', `manifests/${args.version}.yml`, load],
    ['portable-latest.json', `manifests/portable-${args.version}.json`, JSON.parse],
  ]) {
    if (!(await originBytes(s3, args, source)).equals(feeds[name])) {
      throw new Error(`Promotion stopped: origin ${source} differs from its public copy.`);
    }
    const current = await originBytes(s3, args, name);
    const live = assertLegacyVersion(parse(current.toString('utf8'))?.version);
    if (isOlder(args.version, live) || (live === args.version && !current.equals(feeds[name]))) {
      throw new Error(`Promotion stopped: ${name} already serves a newer or different release.`);
    }
  }
}

// Origin reads bypass the public CDN: cached feeds must never authorize deletion.
async function assertCurrentFeeds(s3, args, expectedFeeds) {
  for (const name of ['latest.yml', 'portable-latest.json']) {
    const bytes = await originBytes(s3, args, name);
    if (!expectedFeeds[name] || !bytes.equals(expectedFeeds[name])) {
      throw new Error(`Retention stopped: origin ${name} differs from the verified release.`);
    }
  }
}

export async function pruneUpdates(s3, args, expectedFeeds, { dryRun = true, log = console.log } = {}) {
  if (args.bucket !== 'adept-software-updates') throw new Error('Retention is restricted to adept-software-updates.');
  planRetention([], args);
  const requiredNames = releaseObjectNames(args.version);
  readUpdatePair(args.version, expectedFeeds);
  await assertCurrentFeeds(s3, args, expectedFeeds);
  for (const name of requiredNames) {
    await s3.send(new HeadObjectCommand({ Bucket: args.bucket, Key: `${args.prefix}/${name}` }));
  }
  const objects = [];
  let continuationToken;
  const seenTokens = new Set();
  do {
    const page = await s3.send(new ListObjectsV2Command({
      Bucket: args.bucket, Prefix: `${args.prefix}/`, ContinuationToken: continuationToken,
    }));
    objects.push(...(page.Contents ?? []));
    continuationToken = page.IsTruncated ? page.NextContinuationToken : undefined;
    if (page.IsTruncated && (!continuationToken || seenTokens.has(continuationToken))) {
      throw new Error('Retention stopped: incomplete or repeated R2 listing cursor.');
    }
    seenTokens.add(continuationToken);
  } while (continuationToken);
  const obsolete = planRetention(objects, args);
  const bytes = obsolete.reduce((sum, object) => sum + (object.Size ?? 0), 0);
  log(`Retention ${dryRun ? 'dry run' : 'cleanup'}: ${obsolete.length} obsolete objects, ${bytes} bytes; keeping ${args.version}, newer staged versions and unrecognized keys.`);
  for (const object of obsolete) log(`${dryRun ? 'Would delete' : 'Selected'} ${object.Key} (${object.Size ?? 0} bytes)`);
  if (!dryRun) {
    for (let offset = 0; offset < obsolete.length; offset += 1000) {
      await assertCurrentFeeds(s3, args, expectedFeeds);
      const batch = obsolete.slice(offset, offset + 1000).map(object => ({ Key: object.Key }));
      const result = await s3.send(new DeleteObjectsCommand({
        Bucket: args.bucket, Delete: { Objects: batch, Quiet: true },
      }));
      if (result.Errors?.length) {
        throw new Error(`R2 retention deletion failed: ${result.Errors.map(error => `${error.Key}: ${error.Code}`).join(', ')}`);
      }
      log(`Deleted ${batch.length} obsolete update objects.`);
    }
  }
  return { objects: obsolete.length, bytes, dryRun };
}
