import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { CatalogSession } from '../../src/services/catalogSession';
import { generateVerseCode } from '../../src/services/verseGenerator';
import { publicApiBundles, publicApiConfig, publicApiDisplayGroups, publicApiItems } from '../public-api-fixture';
import { FLASHLIGHT_TAG_IDENTITY_OPERATIONS, FLASHLIGHT_TAG_MODULE_CONFIGURATION, flashlightTagCatalog } from './flashlight-tag-identity-fixture';

// Keep generated asset references in memory only. Use the repository fixtures, never a live project.
export function goldenSources(generate = generateVerseCode) {
  const catalog = new CatalogSession(flashlightTagCatalog());
  const adopted = catalog.applyPatch(FLASHLIGHT_TAG_IDENTITY_OPERATIONS, '1', true, {
    existingProject: true,
    moduleConfiguration: FLASHLIGHT_TAG_MODULE_CONFIGURATION,
  }).snapshot;
  const complex = JSON.parse(readFileSync('tests/fixtures/phase21-complex-project.json', 'utf8'));
  return {
    adopted: generate(adopted.entitlements, adopted.bundles, adopted.config, adopted.storefrontMembership, adopted.retiredVerseKeys),
    complex: generate(complex.entitlements, complex.bundles, publicApiConfig, complex.storefrontMembership, complex.retiredVerseKeys),
    publicApi: generate(publicApiItems, publicApiBundles, publicApiConfig, publicApiDisplayGroups),
  };
}

export function fingerprint(source: string) {
  return createHash('sha256').update(source, 'utf8').digest('hex');
}

// Only the listed implementation bodies and state may differ from v4.6.0.
// Hash all other bytes, including the manifest, every public signature and its order.
// A second full-output digest pins the reviewed changes inside those bodies too.
export function unchangedOutput(source: string) {
  const changingBody = /^    (?:OnPlayerAdded|OnPlayerRemoved|OnEntitlementsChanged|TryAcquireMarketplaceUI|ExecutePurchase|ExecuteStorefront|ExecuteDynamicPurchase\w+|AutoConsume\w+|ReconcilePlayerEntitlements|(?:Queue|Remove|Record|Confirm|Hold|Clear|Expire|Check|Consume)\w*Consume(?:Intent|Intents|Delta)|Consume\w+<public>)\(/;
  const changingState = /^    (?:var (?:TransactionSequence|TransactionVisits|\w+_NextConsumeRequestIds):|# Visits and debit requests)/;
  const addedHelper = /^    (?:CurrentVisit|IsCurrentVisit|ChangeVersion)\(/;
  let skipBody = false;
  return source.replace(/^\w+_inventory_listener := class:\n(?:    .*\n){4}\n/m, '').split('\n').filter(line => {
    if (/^    \S/.test(line)) {
      skipBody = changingBody.test(line) || addedHelper.test(line);
      return (!skipBody || line.includes('<public>')) && !changingState.test(line);
    }
    return !skipBody;
  }).join('\n');
}
