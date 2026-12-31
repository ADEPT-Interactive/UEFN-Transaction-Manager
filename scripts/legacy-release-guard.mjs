// Keep the Electron publisher and its destructive retention pass on the 4.x line.
// Runs before npm ci, cloud access, staging or promotion. No third-party imports.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

export function assertLegacyVersion(version) {
  if (typeof version !== 'string' || !/^4\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)$/.test(version)) {
    throw new Error('Only a stable 4.x version can use the legacy update channel.');
  }
  return version;
}

function readPins() {
  const get = name => JSON.parse(readFileSync(new URL('../' + name, import.meta.url), 'utf8'));
  const lock = get('package-lock.json');
  return [get('version.json').version, get('package.json').version, lock.version, lock.packages[''].version];
}

export function assertLegacyTag(tag, pins = readPins()) {
  if (typeof tag !== 'string' || !tag.startsWith('v')) throw new Error('Missing release tag.');
  const version = assertLegacyVersion(tag.slice(1));
  if (pins.length !== 4 || !pins.every(pin => pin === version)) {
    throw new Error('Release tag must match version.json, package.json and both lockfile versions.');
  }
  return version;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [action, input] = process.argv.slice(2);
  if (action === 'tag') {
    if (process.env.GITHUB_REF_TYPE !== 'tag' || process.env.GITHUB_REF_NAME !== input) {
      throw new Error('Only the matching Git tag may stage or promote legacy releases.');
    }
    assertLegacyTag(input);
  } else if (action === 'prune') {
    // Published version may lag a staged draft on the default branch.
    assertLegacyVersion(input);
  } else {
    throw new Error('Expected tag or prune.');
  }
}
