import assert from 'node:assert/strict';
import test from 'node:test';
import { fingerprint, goldenSources, unchangedOutput } from './fixtures/generator-goldens';
import { generateVerseCode } from '../src/services/verseGenerator';
import { parseVerseCode } from '../src/services/verseParser';
import { normalizeEntitlement, parseManagedData } from '../src/services/projectSchema';
import { toPascalCase, validateEntireProject } from '../src/services/validator';
import { duplicateEntitlement } from '../src/services/duplicateEntitlement';
import { COUNTRY_CODE_OPTIONS, EPIC_PLATFORM_FAMILIES } from '../src/constants/offerRestrictions';
import { DEFAULT_PRESETS } from '../src/constants/presets';
import { BundleOffer, EntitlementItem, OfferDisplayGroup, OfferRestrictions, ProjectConfig } from '../src/types/entitlement';

const config: ProjectConfig = {
  contentFolderPath: 'C:\\UEFN\\Project\\Content', targetVerseFileName: 'managed_transactions.verse',
  assetFolderName: 'EntitlementIcons', deviceClassName: 'managed_transactions_device',
  infoModuleName: 'ManagedEntitlementInfo', entitlementsModuleName: 'ManagedEntitlements',
  pricesModuleName: 'ManagedTransactionPrices', offersModuleName: 'ManagedOffers',
  autoBackup: true, enableVerseWorkflowServer: true,
  generateStorefrontBinding: true,
};

const items: EntitlementItem[] = [
  {
    id: 'vip', verseKey: 'vip_pass', name: 'VIP "Pass"', shortDescription: 'Permanent VIP access.',
    description: 'Unlocks VIP access.', priceVBucks: 500, itemType: 'durable', maxCount: 1,
    autoConsume: false, iconTexture: 'EntitlementIcons.Icon_VIP',
    flags: { paidRandomItem: false, paidRandomItemOdds: '', paidArea: true, consequentialToGameplay: true },
    triggers: { generateTriggerBinding: true, generateButtonBinding: true, generateSuccessTriggerBinding: true },
  },
  {
    id: 'crate', verseKey: 'mystery_crate', name: 'Mystery Crate', shortDescription: 'One disclosed random reward.',
    description: 'Contains one reward.', priceVBucks: 100, itemType: 'consumable', maxCount: 10,
    autoConsume: true, iconTexture: 'EntitlementIcons.MysteryCrate',
    flags: { paidRandomItem: true, paidRandomItemOdds: 'Common: 75%, Rare: 25%', paidArea: false, consequentialToGameplay: true },
    triggers: { generateTriggerBinding: true, generateButtonBinding: false, generateSuccessTriggerBinding: true },
  },
];

const bundles: BundleOffer[] = [{
  id: 'starter', verseKey: 'starter_bundle', name: 'Starter Bundle', shortDescription: 'VIP access and one crate.',
  description: 'Two offers sold together.', priceVBucks: 550, iconTexture: 'EntitlementIcons.StarterBundle',
  items: [{ entitlementId: 'vip', quantity: 1 }, { entitlementId: 'crate', quantity: 1 }],
}];

const paidRandomRestrictionName = ['Restrict', 'PaidRandom', 'Items'].join('');

function offerClassBlock(source: string, generatedOfferKey: string): string {
  const marker = `    ${generatedOfferKey}<public> := class`;
  const start = source.indexOf(marker);
  if (start < 0) throw new Error(`Generated offer class not found: ${generatedOfferKey}`);
  const remainder = source.slice(start + marker.length);
  const nextTopLevelLine = remainder.search(/\n {4}\S/);
  return source.slice(start, start + marker.length + (nextTopLevelLine < 0 ? remainder.length : nextTopLevelLine));
}

function restrictionMethod(source: string, generatedOfferKey: string): string | undefined {
  const block = offerClassBlock(source, generatedOfferKey);
  const marker = '        GetMinPurchaseAge<override>';
  const start = block.indexOf(marker);
  if (start < 0) return undefined;
  const end = block.indexOf('\n\n', start);
  return block.slice(start, end < 0 ? block.length : end).replace(/\n$/, '');
}

function metadataDescription(source: string, key: string): string {
  const marker = `    ${toPascalCase(key)}<public> := module:`;
  const start = source.indexOf(marker);
  if (start < 0) throw new Error(`Generated metadata module not found: ${key}`);
  const remainder = source.slice(start + marker.length);
  const nextModule = remainder.search(/\n {4}\S/);
  const block = remainder.slice(0, nextModule < 0 ? remainder.length : nextModule);
  return block.split('\n').find(line => line.includes('Description<public><localizes>')) ?? '';
}

function expectedRestrictionMethod(restrictions: OfferRestrictions): string {
  return [
    '        GetMinPurchaseAge<override>(CountryCode:string, SubdivisionCode:string, PlatformFamily:string)<decides><computes>:int =',
    ...restrictions.blockedCountryCodes.map(country => `            CountryCode <> "${country}"`),
    ...restrictions.blockedPlatformFamilies.map(platform => `            PlatformFamily <> "${platform}"`),
    `            return ${restrictions.minimumPurchaseAge ?? 0}`,
  ].join('\n');
}

function generatedFunctionBlock(source: string, name: string): string {
  const start = source.indexOf(`    ${name}`);
  assert.notEqual(start, -1, `missing generated function ${name}`);
  const remainder = source.slice(start + 1);
  const next = remainder.search(/\n    [A-Za-z_]/);
  return source.slice(start, next < 0 ? source.length : start + 1 + next);
}

type PendingConsume = { requestId: number; remaining: number; succeeded: boolean; buffered: number };

class ConsumeCorrelationModel {
  private nextRequestId = 0;
  private pending: PendingConsume[] = [];
  readonly emitted: number[] = [];

  queue(quantity: number): number {
    if (this.pending.length) return 0;
    const requestId = ++this.nextRequestId;
    this.pending.push({ requestId, remaining: quantity, succeeded: false, buffered: 0 });
    return requestId;
  }

  operationSucceeded(requestId: number): void {
    const updated: PendingConsume[] = [];
    for (const request of this.pending) {
      if (request.requestId !== requestId) {
        updated.push(request);
        continue;
      }
      if (request.buffered > 0) this.emitted.push(request.buffered);
      if (request.remaining > 0) updated.push({ ...request, succeeded: true, buffered: 0 });
    }
    this.pending = updated;
  }

  operationFailed(requestId: number): void {
    this.pending = this.pending.filter(request => request.requestId !== requestId);
  }

  authoritativeDelta(quantity: number): void {
    let remaining = quantity;
    const updated: PendingConsume[] = [];
    for (const request of this.pending) {
      const matched = Math.min(request.remaining, remaining);
      const next = { ...request, remaining: request.remaining - matched, buffered: request.buffered + matched };
      remaining -= matched;
      if (next.succeeded && next.buffered > 0) {
        this.emitted.push(next.buffered);
        next.buffered = 0;
      }
      if (next.remaining > 0 || next.buffered > 0 || !next.succeeded) updated.push(next);
    }
    this.pending = updated;
  }

  overdue(requestId: number): boolean {
    return this.pending.some(request => request.requestId === requestId);
  }

  get pendingRequests(): readonly PendingConsume[] {
    return this.pending;
  }
}

test('generated Verse embeds a lossless managed manifest', () => {
  const source = generateVerseCode(items, bundles, config);
  const parsed = parseVerseCode(source);
  assert.equal(parsed.managed, true);
  assert.equal(parsed.error, undefined);
  assert.deepEqual(JSON.parse(JSON.stringify(parsed.entitlements)), JSON.parse(JSON.stringify(items)));
  assert.deepEqual(JSON.parse(JSON.stringify(parsed.bundles)), JSON.parse(JSON.stringify(bundles)));
});

test('generated device uses authoritative deltas, lifecycle cleanup, and transaction flows', () => {
  const source = generateVerseCode(items, bundles, config);
  assert.match(source, /EntitlementIcons<public> := module \{\}/);
  assert.match(source, /EntitlementChange\.Change > 0/);
  assert.match(source, /ProcessVipPassGrant\(Player, EntitlementChange\.Change\)/);
  assert.doesNotMatch(source, /EntitlementChange\.Quantity/);
  assert.match(source, /PlayerRemovedEvent\(\)\.Subscribe/);
  assert.match(source, /OnEnd<override>\(\):void/);
  assert.match(source, /Subscription\.Cancel\(\)/);
  assert.match(source, /DeviceSubscriptions:\[\]cancelable/);
  assert.match(source, /VipPass_PurchaseTriggers : \[\]trigger_device/);
  assert.match(source, /TriggeredEvent\.Subscribe\(OnVipPassTriggerActivated\)/);
  assert.match(source, /OnVipPassTriggerActivated\(MaybeAgent:\?agent\):void/);
  assert.match(source, /PaidRandomItem<override>:logic = true/);
  assert.equal(source.includes(paidRandomRestrictionName), false);
  assert.match(source, /Odds: Common: 75%, Rare: 25%/);
  assert.match(source, /var MarketplaceUIInFlight:\[player\]logic = map\{\}/);
  assert.match(source, /ExecutePurchase\(Player:player, OfferToBuy:offer, OfferLabel:string\)<suspends>:void/);
  assert.match(source, /ExecuteStorefront\(Player:player, OffersToShow:\[\]offer, Title:message\)<suspends>:void/);
  assert.doesNotMatch(source, /PurchaseInFlight|StorefrontInFlight|ClearPurchaseInFlight|ClearStorefrontInFlight/);
  assert.doesNotMatch(source, /BeginPurchase\(Player\)/);
});

test('generated runtime diagnostics use private debug-gated logger helpers', () => {
  const source = generateVerseCode(items, bundles, config);
  assert.match(source, /UEMLogChannel := class\(log_channel\)\{\}/);
  assert.match(source, /UEMLogger:log = log\{Channel := UEMLogChannel\}/);
  assert.match(source, /LogDebug\(Message:string\):void =\n        if \(EnableDebugLogging\?\):\n            UEMLogger\.Print\("\[UEM\]\[Debug\] " \+ Message, \?Level := log_level\.Debug\)/);
  assert.match(source, /LogWarning\(Message:string\):void =\n        UEMLogger\.Print\("\[UEM\]\[Warning\] " \+ Message, \?Level := log_level\.Warning\)/);
  assert.match(source, /LogError\(Message:string\):void =\n        UEMLogger\.Print\("\[UEM\]\[Error\] " \+ Message, \?Level := log_level\.Error\)/);
  assert.equal((source.match(/UEMLogger\.Print\(/g) ?? []).length, 3);
  assert.equal((source.match(/Print\(/g) ?? []).length, 3, 'all generated Print calls must be inside the logging helpers');
  assert.equal(source.split(/\r?\n/).filter(line => /(?:EnableDebugLogging|UEMLogger|LogDebug|LogWarning|LogError)/.test(line) && line.includes('<public>')).length, 0);
});

test('generated purchase path exposes bounded prompt trace markers', () => {
  const source = generateVerseCode(items, bundles, config);
  assert.match(source, /\[UTM-PROMPT-TRACE\] P4 managed device received key=vip_pass/);
  assert.match(source, /\[UTM-PROMPT-TRACE\] P5 key\/product resolved key=vip_pass/);
  assert.match(source, /\[UTM-PROMPT-TRACE\] P6 generated purchase entered product=\{OfferLabel\}/);
  assert.match(source, /\[UTM-PROMPT-TRACE\] P7 Marketplace invoked product=\{OfferLabel\}/);
  assert.match(source, /\[UTM-PROMPT-TRACE\] P8 returned\/(?:accepted|rejected) product=\{OfferLabel\}/);
});

test('runtime logging policy separates routine debug noise from always-visible failures', () => {
  const source = generateVerseCode(items, bundles, config);
  for (const message of [
    'Device lifecycle started.',
    'Device lifecycle ended.',
    'Player added; reconciling entitlements.',
    'Player removed; releasing runtime state.',
    'Reconciliation started for player.',
    'Granted VIP \\"Pass\\" x{Quantity}.',
    'Marketplace UI request already active for this player.',
    'Opening storefront.',
    'Storefront closed.',
  ]) assert.ok(source.includes(`LogDebug("${message}")`), `missing debug diagnostic: ${message}`);

  const grant = generatedFunctionBlock(source, 'GrantVipPass');
  const consume = generatedFunctionBlock(source, 'ConsumeMysteryCrate');
  assert.match(grant, /LogWarning\("GrantVipPass called with a non-positive quantity\."\)/);
  assert.match(grant, /LogError\("GrantVipPass returned false for VIP \\"Pass\\"\."\)/);
  assert.match(consume, /LogWarning\("ConsumeMysteryCrate called with a non-positive quantity\."\)/);
  assert.match(consume, /LogError\("ConsumeMysteryCrate returned false for Mystery Crate; no Consumed event will be emitted\. request=\{RequestId\} quantity=\{Quantity\}\."\)/);
  assert.doesNotMatch(grant, /EnableDebugLogging/);
  assert.doesNotMatch(consume, /EnableDebugLogging/);

  const purchase = generatedFunctionBlock(source, 'ExecutePurchase');
  assert.match(purchase, /LogDebug\("Purchase was not completed for \{OfferLabel\}\."\)/);
  assert.doesNotMatch(purchase, /Log(?:Warning|Error).*Purchase/);
  const dynamicSource = generateVerseCode(items, [{
    ...bundles[0], id: 'dynamic', verseKey: 'dynamic_bundle', name: 'Dynamic Bundle', dynamicRemaining: true,
    items: [{ entitlementId: 'crate', quantity: 1 }],
  }], config);
  assert.match(dynamicSource, /LogDebug\("Dynamic Bundle has no remaining quantity\."\)/);
  const invalidDynamicSource = generateVerseCode(items, [{
    ...bundles[0], id: 'invalid-dynamic', verseKey: 'invalid_dynamic', name: 'Invalid Dynamic', dynamicRemaining: true,
    items: [{ entitlementId: 'vip', quantity: 1 }, { entitlementId: 'crate', quantity: 1 }],
  }], config);
  assert.match(invalidDynamicSource, /LogError\("Invalid Dynamic has an invalid dynamic remaining configuration\."\)/);
  assert.match(generateVerseCode([], [], config), /LogWarning\("No transaction offers are configured\."\)/);
});

test('consumption signals are correlated to authoritative negative deltas', () => {
  const source = generateVerseCode(items, bundles, config);
  const consume = generatedFunctionBlock(source, 'ConsumeMysteryCrate');
  assert.match(source, /var MysteryCrate_PendingConsumeIntents:\[player\]\[\]tuple\(int, int, logic, int\) = map\{\}/);
  assert.match(source, /Each request stores \(id, authoritative quantity still expected, native success, matched quantity awaiting success\)/);
  assert.match(consume, /RequestId := QueueMysteryCrateConsumeIntent\(Player, Quantity\)/);
  assert.match(consume, /spawn\{CheckMysteryCrateConsumeIntent\(Player, RequestId\)\}/);
  assert.match(consume, /if \(not Result\?\):[\s\S]+RemoveMysteryCrateConsumeIntent\(Player, RequestId\)/);
  assert.match(consume, /else:\n                (?:LogDebug\([^\n]+\)\n                )?ConfirmMysteryCrateConsumeIntent\(Player, RequestId\)/);
  assert.doesNotMatch(consume, /_ConsumedSignal\.Signal/);
  assert.match(source, /RecordMysteryCrateConsumeDelta\(Player, 0 - EntitlementChange\.Change, Cutoff\)/);
  assert.match(source, /ConfirmMysteryCrateConsumeIntent\(Player:player, RequestId:int\):void/);
  assert.match(source, /var RequestedRemaining:int = Request\(1\)[\s\S]*set RequestedRemaining -= MatchedNow/);
  assert.match(source, /OperationSucceeded := Request\(2\)/);
  assert.match(source, /var BufferedMatched:int = Request\(3\)/);
  assert.match(source, /if \(OperationSucceeded\?, BufferedMatched > 0\):/);
  assert.match(source, /EmitMysteryCrateConsumed\(Player, Delivery, RequestId\)/);
  assert.match(source, /EmitMysteryCrateConsumed\(Player:player, Quantity:int, RequestId:int\):void/);
  assert.match(source, /if \(RequestedRemaining > 0 or not OperationSucceeded\?\):/);
  assert.match(source, /set Updated = array\{\(RequestId, RequestedRemaining, true, 0\)\}/);
  assert.doesNotMatch(source, /MatchedMysteryCrate := MatchMysteryCrateConsumeIntents/);
});

test('success trigger outputs follow authoritative event semantics without changing inventory limits', () => {
  const source = generateVerseCode([
    ...items,
    {
      ...items[1],
      id: 'single-use-crate',
      verseKey: 'single_use_crate',
      name: 'Single Use Crate',
      maxCount: 1,
    },
  ], bundles, config);
  assert.match(source, /mystery_crate_entitlement<public> := class[\s\S]+MaxCount<override>:int = 10/);
  assert.match(source, /single_use_crate_entitlement<public> := class[\s\S]+MaxCount<override>:int = 1/);
  assert.match(source, /VipPass_SuccessTriggers : \[\]trigger_device/);
  assert.match(source, /MysteryCrate_SuccessTriggers : \[\]trigger_device/);

  const durableGrant = generatedFunctionBlock(source, 'EmitVipPassGranted');
  assert.equal((durableGrant.match(/Trigger\.Trigger\(Player\)/g) ?? []).length, 1);
  const autoGrant = generatedFunctionBlock(source, 'EmitMysteryCrateGranted');
  assert.doesNotMatch(autoGrant, /SuccessTriggers|Trigger\.Trigger/);
  const autoConsumeStart = source.indexOf('    EmitMysteryCrateConsumed(Player:player');
  assert.notEqual(autoConsumeStart, -1);
  const autoConsume = source.slice(autoConsumeStart, source.indexOf('\n\n', autoConsumeStart));
  assert.equal((autoConsume.match(/Trigger\.Trigger\(Player\)/g) ?? []).length, 1);
  assert.doesNotMatch(generatedFunctionBlock(source, 'ReconcilePlayerEntitlements'), /SuccessTriggers|Trigger\.Trigger/);
  assert.match(source, /\[AUTO-CONSUME\] grant observed key=mystery_crate quantity=\{Quantity\}/);
  assert.match(source, /\[AUTO-CONSUME\] consume requested key=mystery_crate quantity=\{Quantity\} request=\{RequestId\}/);
  assert.match(source, /\[AUTO-CONSUME\] native consume result=true key=mystery_crate request=\{RequestId\}/);
  assert.match(source, /\[AUTO-CONSUME\] negative delta observed key=mystery_crate quantity=\{Quantity\}/);
  assert.match(source, /\[AUTO-CONSUME\] consumed outcome emitted key=mystery_crate quantity=\{Quantity\} request=\{RequestId\}/);
});

test('two-sided consumption correlation handles both orderings, failure, serialized quantities, and late settlement', () => {
  const resultFirst = new ConsumeCorrelationModel();
  const resultFirstRequest = resultFirst.queue(1);
  resultFirst.operationSucceeded(resultFirstRequest);
  assert.deepEqual(resultFirst.emitted, []);
  resultFirst.authoritativeDelta(1);
  assert.deepEqual(resultFirst.emitted, [1]);
  assert.deepEqual(resultFirst.pendingRequests, []);

  const deltaFirst = new ConsumeCorrelationModel();
  const deltaFirstRequest = deltaFirst.queue(1);
  deltaFirst.authoritativeDelta(1);
  assert.deepEqual(deltaFirst.emitted, []);
  deltaFirst.operationSucceeded(deltaFirstRequest);
  assert.deepEqual(deltaFirst.emitted, [1]);

  const failedAfterEarlyDelta = new ConsumeCorrelationModel();
  const failedRequest = failedAfterEarlyDelta.queue(1);
  failedAfterEarlyDelta.authoritativeDelta(1);
  failedAfterEarlyDelta.operationFailed(failedRequest);
  assert.deepEqual(failedAfterEarlyDelta.emitted, []);

  const quantity = new ConsumeCorrelationModel();
  const quantityRequest = quantity.queue(5);
  quantity.authoritativeDelta(2);
  quantity.operationSucceeded(quantityRequest);
  quantity.authoritativeDelta(3);
  assert.deepEqual(quantity.emitted, [2, 3]);
  assert.deepEqual(quantity.pendingRequests, []);

  const serialized = new ConsumeCorrelationModel();
  const first = serialized.queue(2);
  assert.equal(serialized.queue(3), 0);
  serialized.authoritativeDelta(1);
  serialized.operationFailed(first);
  const retry = serialized.queue(3);
  serialized.operationSucceeded(retry);
  serialized.authoritativeDelta(2);
  assert.equal(serialized.queue(1), 0);
  serialized.authoritativeDelta(1);
  assert.deepEqual(serialized.emitted, [2, 1]);
  assert.deepEqual(serialized.pendingRequests, []);
  assert.ok(serialized.queue(1) > retry);

  const timeout = new ConsumeCorrelationModel();
  const timeoutRequest = timeout.queue(1);
  timeout.authoritativeDelta(1);
  assert.equal(timeout.overdue(timeoutRequest), true);
  assert.deepEqual(timeout.emitted, []);
  timeout.operationSucceeded(timeoutRequest);
  assert.deepEqual(timeout.emitted, [1]);
  const noDeltaTimeout = new ConsumeCorrelationModel();
  const noDeltaRequest = noDeltaTimeout.queue(1);
  noDeltaTimeout.operationSucceeded(noDeltaRequest);
  assert.equal(noDeltaTimeout.overdue(noDeltaRequest), true);
  assert.deepEqual(noDeltaTimeout.emitted, []);
  noDeltaTimeout.authoritativeDelta(1);
  assert.deepEqual(noDeltaTimeout.emitted, [1]);
  assert.equal(noDeltaTimeout.overdue(noDeltaRequest), false);

  const unrelatedRemoval = new ConsumeCorrelationModel();
  unrelatedRemoval.authoritativeDelta(1);
  assert.deepEqual(unrelatedRemoval.emitted, []);

  const duplicateResult = new ConsumeCorrelationModel();
  const duplicateRequest = duplicateResult.queue(1);
  duplicateResult.authoritativeDelta(1);
  duplicateResult.operationSucceeded(duplicateRequest);
  duplicateResult.operationSucceeded(duplicateRequest);
  assert.deepEqual(duplicateResult.emitted, [1]);
});

test('Marketplace UI execution is unified and acquired before spawning', () => {
  const source = generateVerseCode(items, bundles, config, [
    { id: 'coin-store', verseKey: 'coin_store', name: 'Coin Store', generateTriggerBinding: true, entries: [{ entitlementId: 'crate' }] },
  ]);

  assert.equal((source.match(/BuyOffer\(/g) ?? []).length, 1);
  assert.equal((source.match(/ShowOffersDialog\(/g) ?? []).length, 1);
  assert.equal((source.match(/^    ExecutePurchase\(/gm) ?? []).length, 1);
  assert.equal((source.match(/^    ExecuteStorefront\(/gm) ?? []).length, 1);
  assert.equal((source.match(/^    ExecuteBuy/gm) ?? []).length, 0);
  assert.equal((source.match(/OffersAndRelease/g) ?? []).length, 0);
  assert.doesNotMatch(source, /PurchaseInFlight|StorefrontInFlight/);

  for (const helper of [
    'OpenVipPassPurchase', 'OpenMysteryCratePurchase', 'OpenStarterBundlePurchase', 'OpenAllOffersStore', 'OpenCoinStore',
  ]) {
    const block = source.slice(source.indexOf(`    ${helper}<public>`), source.indexOf('\n\n', source.indexOf(`    ${helper}<public>`)));
    assert.match(block, new RegExp(`${helper}<public>\\(Player:player\\):void =[\\s\\S]*?        Acquired := TryAcquireMarketplaceUI\\(Player\\)\\n        if \\(Acquired\\?\\):\\n            spawn\\{`));
  }

  assert.match(source, /ExecutePurchase\(Player:player, OfferToBuy:offer, OfferLabel:string\)<suspends>:void =\n        Visit := CurrentVisit\(Player\)\n        LogDebug\("Opening purchase for \{OfferLabel\}\."\)\n        LogDebug\("\[UTM-PROMPT-TRACE\] P6 generated purchase entered product=\{OfferLabel\}\."\)\n        LogDebug\("\[UTM-PROMPT-TRACE\] P7 Marketplace invoked product=\{OfferLabel\}\."\)\n        WasPurchased := BuyOffer\(Player, OfferToBuy\)\n        if \(WasPurchased\?\):\n            LogDebug\("\[UTM-PROMPT-TRACE\] P8 returned\/accepted product=\{OfferLabel\}\."\)\n        else:\n            LogDebug\("\[UTM-PROMPT-TRACE\] P8 returned\/rejected product=\{OfferLabel\}\."\)\n            LogDebug\("Purchase was not completed for \{OfferLabel\}\."\)\n        if \(IsCurrentVisit\[Player, Visit\]\):\n            ReleaseMarketplaceUI\(Player\)/);
  assert.match(source, /ExecuteStorefront\(Player:player, OffersToShow:\[\]offer, Title:message\)<suspends>:void =\n        Visit := CurrentVisit\(Player\)\n        LogDebug\("Opening storefront\."\)\n        ShowOffersDialog\(Player, OffersToShow, \?Title := Title\)\n        LogDebug\("Storefront closed\."\)\n        if \(IsCurrentVisit\[Player, Visit\]\):\n            ReleaseMarketplaceUI\(Player\)/);
  assert.match(source, /OnPlayerRemoved\(Player:player\):void =\n        LogDebug\("Player removed; releasing runtime state\."\)\n        RemovePlayerSubscription\(Player\)\n        ReleaseMarketplaceUI\(Player\)/);
});

test('dynamic preflight and non-UI helpers cannot strand or acquire the UI lock', () => {
  const dynamicBundle: BundleOffer = {
    ...structuredClone(bundles[0]),
    id: 'dynamic', verseKey: 'dynamic_bundle', name: 'Dynamic Bundle', dynamicRemaining: true,
    items: [{ entitlementId: 'crate', quantity: 1 }],
  };
  const source = generateVerseCode(items, [dynamicBundle], config);
  const dynamicStart = source.indexOf('    ExecuteDynamicPurchaseDynamicBundle');
  const dynamicEnd = source.indexOf('\n\n', dynamicStart);
  const dynamicBody = source.slice(dynamicStart, dynamicEnd);
  assert.match(dynamicBody, /RemainingCount > 0\)[\s\S]+ExecutePurchase\(Player, DynamicOffer, "Dynamic Bundle"\)/);
  assert.match(dynamicBody, /else:[\s\S]+ReleaseMarketplaceUI\(Player\)/);

  const bodyOf = (name: string): string => {
    const start = source.indexOf(`    ${name}`);
    assert.notEqual(start, -1, `missing ${name}`);
    const remainder = source.slice(start + 1);
    const next = remainder.search(/\n    [A-Za-z_]/);
    return source.slice(start, next < 0 ? source.length : start + 1 + next);
  };
  for (const helper of ['GrantVipPass', 'ConsumeMysteryCrate', 'GetVipPassCount', 'HasVipPass', 'ReconcilePlayerEntitlements']) {
    assert.doesNotMatch(bodyOf(helper), /MarketplaceUIInFlight|TryAcquireMarketplaceUI|ReleaseMarketplaceUI/);
  }

  const emptyStore = generateVerseCode([], [], config);
  assert.match(emptyStore, /ShowAllOffers\(Player:player\)<suspends>:void =\n        LogWarning\("No transaction offers are configured\."\)\n        ReleaseMarketplaceUI\(Player\)/);
});

test('voluntary purchase flows are not guarded by creator-messaging restrictions', () => {
  const directPromptRestrictionName = ['Restrict', 'DirectPrompts', 'ToPurchase'].join('');
  const regularSource = generateVerseCode([items[0]], [], { ...config, generateStorefrontBinding: false });
  const mixedSource = generateVerseCode(items, bundles, config);

  for (const source of [regularSource, mixedSource]) {
    assert.equal(source.includes(directPromptRestrictionName), false);
  }
  assert.match(regularSource, /OpenVipPassPurchase<public>\(Player:player\):void =[\s\S]*?        Acquired := TryAcquireMarketplaceUI\(Player\)\n        if \(Acquired\?\):/);
  assert.match(mixedSource, /OpenMysteryCratePurchase<public>\(Player:player\):void =[\s\S]*?        Acquired := TryAcquireMarketplaceUI\(Player\)\n        if \(Acquired\?\):/);
  assert.equal(mixedSource.includes(paidRandomRestrictionName), false);
  assert.match(regularSource, /spawn\{ExecutePurchase\(Player, ManagedOffers\.vip_pass_offer\{\}, "VIP \\"Pass\\""\)\}/);
  assert.match(mixedSource, /ExecuteStorefront\(Player, array\{ManagedOffers\.vip_pass_offer\{\}, ManagedOffers\.mystery_crate_offer\{\}, ManagedOffers\.starter_bundle_offer\{\}\}, AllOffersStoreTitle\)/);
});

test('paid-random metadata, not a manual guard, covers every generated Marketplace purchase path', () => {
  const random = structuredClone(items[1]);
  random.alternateOffers = [{
    id: 'crate-mobile', verseKey: 'mystery_crate_mobile', name: 'Mystery Crate Mobile',
    shortDescription: 'One disclosed random reward on mobile.', description: 'Contains one reward.',
    priceVBucks: 100, iconTexture: 'EntitlementIcons.MysteryCrate',
    restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: [] },
  }];
  const nonRandomBundle: BundleOffer = {
    ...bundles[0], id: 'vip-only', verseKey: 'vip_only_bundle', name: 'VIP Only Bundle',
    items: [{ entitlementId: 'vip', quantity: 1 }],
  };
  const multiRandomBundle: BundleOffer = {
    ...bundles[0], id: 'random-multi', verseKey: 'random_multi_bundle', name: 'Random Multi Bundle',
    items: [{ entitlementId: 'vip', quantity: 1 }, { entitlementId: 'crate', quantity: 1 }],
  };
  const dynamicRandomBundle: BundleOffer = {
    ...bundles[0], id: 'dynamic-random', verseKey: 'dynamic_random_bundle', name: 'Dynamic Random Bundle',
    dynamicRemaining: true, items: [{ entitlementId: 'crate', quantity: 1 }],
  };
  const source = generateVerseCode(
    [items[0], random],
    [nonRandomBundle, multiRandomBundle, dynamicRandomBundle],
    config,
    [{
      id: 'random-store', verseKey: 'random_store', name: 'Random Store', generateTriggerBinding: false,
      entries: [{ entitlementId: 'crate' }, { bundleId: 'random-multi' }],
    }],
  );

  assert.equal(source.includes(paidRandomRestrictionName), false);
  assert.match(source, /vip_pass_entitlement<public> := class<concrete>/);
  assert.match(source, /PaidRandomItem<override>:logic = true/);
  for (const helper of ['OpenMysteryCratePurchase', 'OpenMysteryCrateMobilePurchase', 'OpenVipOnlyBundlePurchase', 'OpenRandomMultiBundlePurchase', 'OpenDynamicRandomBundlePurchase']) {
    assert.match(source, new RegExp(`${helper}<public>\\(Player:player\\):void =[\\s\\S]*?        Acquired := TryAcquireMarketplaceUI\\(Player\\)\\n        if \\(Acquired\\?\\):`));
  }
  assert.match(source, /ExecutePurchase\(Player, DynamicOffer, "Dynamic Random Bundle"\)/);
  assert.match(source, /ExecuteStorefront\(Player, array\{ManagedOffers\.vip_pass_offer\{\}, ManagedOffers\.mystery_crate_offer\{\}, ManagedOffers\.mystery_crate_mobile_offer\{\}, ManagedOffers\.vip_only_bundle_offer\{\}, ManagedOffers\.random_multi_bundle_offer\{\}\}, AllOffersStoreTitle\)/);
  assert.match(source, /ShowRandomStoreOffers\(Player:player\)<suspends>:void =\n        ExecuteStorefront\(Player, array\{ManagedOffers\.mystery_crate_offer\{\}, ManagedOffers\.random_multi_bundle_offer\{\}\}, RandomStoreTitle\)/);
  assert.match(source, /ConsumeMysteryCrate<public>/);
});

test('empty paid-random odds remain optional for direct offer descriptions', () => {
  const random = structuredClone(items[1]);
  random.flags.paidRandomItemOdds = '';
  random.description = 'x'.repeat(500);
  const source = generateVerseCode([random], [], config);

  assert.doesNotMatch(source, /Odds:/);
  const issues = validateEntireProject([random], [], config);
  assert.equal(issues.some(issue => issue.ruleName === 'random_item_description_length'), false);
  assert.deepEqual(issues.filter(issue => issue.severity === 'error'), []);
});

test('only actual odds values are appended across direct, alternate, and bundle descriptions', () => {
  const regularA = structuredClone(items[0]);
  regularA.id = 'regular-a';
  regularA.verseKey = 'regular_a';
  regularA.name = 'Regular A';
  const regularB = structuredClone(regularA);
  regularB.id = 'regular-b';
  regularB.verseKey = 'regular_b';
  regularB.name = 'Regular B';

  const supplied = structuredClone(items[1]);
  supplied.id = 'random-supplied';
  supplied.verseKey = 'random_supplied';
  supplied.name = 'Random Supplied';
  supplied.alternateOffers = [{
    id: 'random-supplied-alt', verseKey: 'random_supplied_alt', name: 'Random Supplied Alt',
    shortDescription: 'Alternate disclosed random reward.', description: 'Contains one reward.',
    priceVBucks: 100, iconTexture: 'EntitlementIcons.MysteryCrate',
    restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: [] },
  }];

  const empty = structuredClone(supplied);
  empty.id = 'random-empty';
  empty.verseKey = 'random_empty';
  empty.name = 'Random Empty';
  empty.flags.paidRandomItemOdds = '';
  empty.alternateOffers = [{
    id: 'random-empty-alt', verseKey: 'random_empty_alt', name: 'Random Empty Alt',
    shortDescription: 'Alternate random reward.', description: 'Contains one reward.',
    priceVBucks: 100, iconTexture: 'EntitlementIcons.MysteryCrate',
    restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: [] },
  }];

  const noRandomBundle: BundleOffer = {
    ...bundles[0], id: 'no-random', verseKey: 'no_random_bundle', name: 'No Random Bundle',
    items: [{ entitlementId: regularA.id, quantity: 1 }, { entitlementId: regularB.id, quantity: 1 }],
  };
  const suppliedBundle: BundleOffer = {
    ...bundles[0], id: 'supplied-bundle', verseKey: 'supplied_bundle', name: 'Supplied Bundle',
    items: [{ entitlementId: supplied.id, quantity: 1 }, { entitlementId: regularA.id, quantity: 1 }],
  };
  const emptyBundle: BundleOffer = {
    ...bundles[0], id: 'empty-bundle', verseKey: 'empty_bundle', name: 'Empty Bundle',
    items: [{ entitlementId: empty.id, quantity: 1 }, { entitlementId: regularB.id, quantity: 1 }],
  };
  const mixedBundle: BundleOffer = {
    ...bundles[0], id: 'mixed-bundle', verseKey: 'mixed_bundle', name: 'Mixed Bundle',
    items: [{ entitlementId: supplied.id, quantity: 1 }, { entitlementId: empty.id, quantity: 1 }],
  };
  const source = generateVerseCode(
    [regularA, regularB, supplied, empty],
    [noRandomBundle, suppliedBundle, emptyBundle, mixedBundle],
    config,
  );

  assert.doesNotMatch(metadataDescription(source, regularA.verseKey), /Odds:/);
  assert.match(metadataDescription(source, supplied.verseKey), /Odds: Common: 75%, Rare: 25%/);
  assert.doesNotMatch(metadataDescription(source, empty.verseKey), /Odds:/);
  assert.match(metadataDescription(source, 'random_supplied_alt'), /Odds: Common: 75%, Rare: 25%/);
  assert.doesNotMatch(metadataDescription(source, 'random_empty_alt'), /Odds:/);
  assert.doesNotMatch(metadataDescription(source, noRandomBundle.verseKey), /Odds:/);
  assert.match(metadataDescription(source, suppliedBundle.verseKey), /Odds: Random Supplied: Common: 75%, Rare: 25%/);
  assert.doesNotMatch(metadataDescription(source, emptyBundle.verseKey), /Odds:/);
  assert.match(metadataDescription(source, mixedBundle.verseKey), /Odds: Random Supplied: Common: 75%, Rare: 25%/);
  assert.doesNotMatch(metadataDescription(source, mixedBundle.verseKey), /Random Empty:/);

  const suppliedLongAlternate = structuredClone(supplied);
  suppliedLongAlternate.alternateOffers![0].description = 'x'.repeat(500);
  const suppliedAlternateIssues = validateEntireProject([suppliedLongAlternate], [], config);
  assert.ok(suppliedAlternateIssues.some(issue => issue.ruleName === 'random_item_description_length' && issue.field === 'alternateOffers.0.description'));
  const emptyLongAlternate = structuredClone(empty);
  emptyLongAlternate.alternateOffers![0].description = 'x'.repeat(500);
  const emptyAlternateIssues = validateEntireProject([emptyLongAlternate], [], config);
  assert.equal(emptyAlternateIssues.some(issue => issue.ruleName === 'random_item_description_length'), false);
});

test('saved paid-random odds survive manifest reopen and regeneration for old and current schemas', () => {
  const supplied = structuredClone(items[1]);
  supplied.id = 'saved-supplied';
  supplied.verseKey = 'saved_supplied';
  const empty = structuredClone(items[1]);
  empty.id = 'saved-empty';
  empty.verseKey = 'saved_empty';
  empty.flags.paidRandomItemOdds = '';

  const source = generateVerseCode([supplied, empty], [], config);
  const reopened = parseVerseCode(source);
  assert.equal(reopened.managed, true);
  assert.equal(reopened.entitlements.find(item => item.id === supplied.id)?.flags.paidRandomItemOdds, supplied.flags.paidRandomItemOdds);
  assert.equal(reopened.entitlements.find(item => item.id === empty.id)?.flags.paidRandomItemOdds, '');
  assert.deepEqual(validateEntireProject(reopened.entitlements, reopened.bundles, config).filter(issue => issue.severity === 'error'), []);

  for (const schemaVersion of [2, 3, 4] as const) {
    const parsed = parseManagedData({ schemaVersion, entitlements: [supplied, empty], bundles: [] });
    assert.equal(parsed.entitlements[0].flags.paidRandomItemOdds, supplied.flags.paidRandomItemOdds);
    assert.equal(parsed.entitlements[1].flags.paidRandomItemOdds, '');
    const regenerated = generateVerseCode(parsed.entitlements, parsed.bundles, config);
    assert.match(metadataDescription(regenerated, supplied.verseKey), /Odds: Common: 75%, Rare: 25%/);
    assert.doesNotMatch(metadataDescription(regenerated, empty.verseKey), /Odds:/);
  }
});

test('missing trigger settings migrate to the default offer trigger binding', () => {
  const normalized = normalizeEntitlement({ ...items[0], triggers: { generateButtonBinding: false } }, 0);
  assert.equal(normalized.triggers.generateTriggerBinding, true);
  assert.equal('triggerDeviceName' in normalized.triggers, false);
});

test('bundle metadata and offer references are generated', () => {
  const source = generateVerseCode(items, bundles, config);
  assert.match(source, /StarterBundle<public> := module:/);
  assert.match(source, /starter_bundle_offer<public> := class\(bundle_offer\):/);
  assert.match(source, /\(vip_pass_offer\{\}, 1\)/);
  assert.match(source, /\(mystery_crate_offer\{\}, 1\)/);
  assert.match(source, /OpenStarterBundlePurchase<public>/);
  assert.match(source, /ExecuteStorefront\(Player, array\{ManagedOffers\.vip_pass_offer\{\}, ManagedOffers\.mystery_crate_offer\{\}, ManagedOffers\.starter_bundle_offer\{\}\}, AllOffersStoreTitle\)/);
  assert.match(source, /Starter Bundle.*Odds: Mystery Crate: Common: 75%, Rare: 25%/s);
  assert.doesNotMatch(source, /VipPassOwnershipVerifiedEvent/);
});

test('unmanaged Verse is refused rather than guessed', () => {
  const parsed = parseVerseCode('example := class(creative_device):');
  assert.equal(parsed.managed, false);
  assert.equal(parsed.entitlements.length, 0);
  assert.match(parsed.error ?? '', /left untouched/i);
});

test('project validator covers schema, identifiers, offers, and config', () => {
  assert.deepEqual(validateEntireProject(items, bundles, config).filter(issue => issue.severity === 'error'), []);
  const invalid = structuredClone(items);
  invalid[0].priceVBucks = 125;
  invalid[1].flags.paidRandomItemOdds = 'Rare rewards available';
  const rules = validateEntireProject(invalid, bundles, config).map(issue => issue.ruleName);
  assert.ok(rules.includes('price_bounds_and_step'));
  assert.equal(rules.includes('random_item_odds'), false);
});

test('new marketplace safeguards and public helpers are generated', () => {
  const featureItems = structuredClone(items);
  const featureBundles = structuredClone(bundles);
  featureItems[0].offerRestrictions = { minimumPurchaseAge: 13, blockedCountryCodes: ['CN'], blockedPlatformFamilies: ['Android'] };
  featureBundles[0].restrictions = { minimumPurchaseAge: 18, blockedCountryCodes: ['US'], blockedPlatformFamilies: ['Windows'] };
  featureItems[0].durationDescription = 'Lasts 7 days after purchase';
  featureItems[0].alternateOffers = [{
    id: 'vip-alt', verseKey: 'vip_pass_mobile', name: 'VIP Mobile', shortDescription: 'Mobile VIP access.', description: 'VIP access for mobile.', priceVBucks: 400,
    iconTexture: 'EntitlementIcons.Icon_VIP', restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: [] },
  }];
  const featureConfig = { ...config, generateStorefrontBinding: true };
  const source = generateVerseCode(featureItems, featureBundles, featureConfig);
  assert.match(source, /ShowOffersDialog\(Player/);
  assert.match(source, /GetMinPurchaseAge<override>/);
  assert.equal(restrictionMethod(source, 'vip_pass_offer'), expectedRestrictionMethod(featureItems[0].offerRestrictions!));
  assert.equal(restrictionMethod(source, 'starter_bundle_offer'), expectedRestrictionMethod(featureBundles[0].restrictions!));
  assert.equal(restrictionMethod(source, 'vip_pass_mobile_offer'), undefined);
  assert.match(source, /AwaitVipPassGrantedEvent<public>\(\)<suspends>:tuple\(player, int\)/);
  assert.match(source, /GrantVipPass<public>/);
  assert.match(source, /ConsumeMysteryCrate<public>/);
  assert.match(source, /vip_pass_mobile_offer<public>/);
  assert.match(source, /AllOffersStore_OpenButtons : \[\]button_device/);
  assert.doesNotMatch(source, /ZoneEntered|mutator_zone_device|Shop zone entered|automatic zone prompt/i);
});

test('generated managed-file guidance keeps gameplay integration in external Verse', () => {
  const source = generateVerseCode(items, bundles, config);

  assert.match(source, /Generated and managed by ADEPT Interactive UEFN Transaction Manager\. Do not edit manually\./);
  assert.match(source, /Configure through Transaction Manager and integrate from your own Verse using the generated public API/);
  assert.match(source, /Await the generated entitlement delta notifications from your own Verse to apply gameplay effects/);
  assert.match(source, /Do not edit these handlers; regeneration may replace the managed implementation/);
  assert.doesNotMatch(source, /Apply gameplay benefits here/);
  assert.doesNotMatch(source, /Do not rely on BuyOffer or GrantEntitlement return values/);
});

test('canonical ownership and count helpers query entitlement state once and exclude offers', () => {
  const itemWithAlternate = structuredClone(items[0]);
  itemWithAlternate.alternateOffers = [{
    id: 'vip-alt', verseKey: 'vip_pass_mobile', name: 'VIP Mobile', shortDescription: 'Mobile VIP access.', description: 'VIP access for mobile.', priceVBucks: 400,
    iconTexture: 'EntitlementIcons.Icon_VIP', restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: [] },
  }];
  const source = generateVerseCode([itemWithAlternate, items[1]], bundles, config, [{
    id: 'coin-store', verseKey: 'coin_store', name: 'Coin Store', generateTriggerBinding: false,
    entries: [{ entitlementId: 'vip' }, { bundleId: 'starter' }],
  }]);

  for (const [stem, verseKey] of [['VipPass', 'vip_pass'], ['MysteryCrate', 'mystery_crate']] as const) {
    assert.match(source, new RegExp(`Get${stem}Count<public>\\(Player:player\\)<suspends>:int`));
    assert.match(source, new RegExp(`Has${stem}<public>\\(Player:player\\)<suspends>:logic`));
    assert.match(source, new RegExp(`Get${stem}Count<public>[\\s\\S]+GetPurchasedEntitlements\\(Player, ManagedEntitlements\\.${verseKey}_entitlement\\)`));
    assert.match(source, new RegExp(`Has${stem}<public>[\\s\\S]+OwnedCount := Get${stem}Count\\(Player\\)[\\s\\S]+if \\(OwnedCount > 0\\):[\\s\\S]+return true[\\s\\S]+false`));
  }

  const reconciliation = generatedFunctionBlock(source, 'ReconcilePlayerEntitlements');
  assert.equal((reconciliation.match(/GetPurchasedEntitlements\(/g) ?? []).length, 1);
  assert.match(reconciliation, /GetPurchasedEntitlements\(Player, ManagedEntitlements\.basic_entitlement\)/);
  assert.match(reconciliation, /var VipPassOwnedCount:int = 0/);
  assert.match(reconciliation, /var MysteryCrateOwnedCount:int = 0/);
  assert.match(reconciliation, /if \(ManagedEntitlements\.vip_pass_entitlement\[Purchase\(0\)\]\):/);
  assert.match(reconciliation, /if \(ManagedEntitlements\.mystery_crate_entitlement\[Purchase\(0\)\]\):/);
  assert.doesNotMatch(reconciliation, /GetVipPassCount\(Player\)|GetMysteryCrateCount\(Player\)/);
  assert.match(reconciliation, /VipPass_ReconciledSignal\.Signal\(\(Player, VipPassOwnedCount\)\)/);
  assert.match(reconciliation, /MysteryCrate_ReconciledSignal\.Signal\(\(Player, MysteryCrateOwnedCount\)\)/);

  assert.equal((source.match(/GetVipPassCount<public>/g) ?? []).length, 1);
  assert.equal((source.match(/HasVipPass<public>/g) ?? []).length, 1);
  assert.doesNotMatch(source, /GetVipPassMobileCount<public>|HasVipPassMobile<public>/);
  assert.doesNotMatch(source, /GetStarterBundleCount<public>|HasStarterBundle<public>/);
  assert.doesNotMatch(source, /GetCoinStoreCount<public>|HasCoinStore<public>/);
  assert.match(source, /GetMysteryCrateCount<public>[\s\S]+ManagedEntitlements\.mystery_crate_entitlement/);
  assert.match(source, /GetMysteryCrateCount<public>[\s\S]+if \(Purchase := Purchases\[0\]\):[\s\S]+return Purchase\(1\)[\s\S]+0/);
});

test('GetMinPurchaseAge emits every configured restriction with a return and omits no-op overrides', () => {
  const cases: Array<{ name: string; restrictions?: OfferRestrictions }> = [
    { name: 'country only', restrictions: { blockedCountryCodes: ['CG'], blockedPlatformFamilies: [] } },
    { name: 'platform only', restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: ['Xbox'] } },
    { name: 'minimum age only', restrictions: { minimumPurchaseAge: 19, blockedCountryCodes: [], blockedPlatformFamilies: [] } },
    { name: 'country and minimum age', restrictions: { minimumPurchaseAge: 13, blockedCountryCodes: ['CN'], blockedPlatformFamilies: [] } },
    { name: 'platform and minimum age', restrictions: { minimumPurchaseAge: 16, blockedCountryCodes: [], blockedPlatformFamilies: ['Android'] } },
    { name: 'country and platform', restrictions: { blockedCountryCodes: ['IR'], blockedPlatformFamilies: ['Windows'] } },
    { name: 'country platform and minimum age', restrictions: { minimumPurchaseAge: 18, blockedCountryCodes: ['US', 'CA', 'GB'], blockedPlatformFamilies: ['Windows', 'Xbox', 'PlayStation'] } },
    { name: 'minimum age zero with country and platform', restrictions: { minimumPurchaseAge: 0, blockedCountryCodes: ['CC'], blockedPlatformFamilies: ['Nintendo'] } },
    { name: 'no restrictions' },
    { name: 'empty restrictions object', restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: [] } },
  ];

  for (const testCase of cases) {
    const item = structuredClone(items[0]);
    if (testCase.restrictions) item.offerRestrictions = testCase.restrictions;
    const source = generateVerseCode([item], [], { ...config, generateStorefrontBinding: false });
    const method = restrictionMethod(source, 'vip_pass_offer');

    if (!testCase.restrictions || (testCase.restrictions.blockedCountryCodes.length === 0 && testCase.restrictions.blockedPlatformFamilies.length === 0 && testCase.restrictions.minimumPurchaseAge === undefined)) {
      assert.equal(method, undefined, testCase.name);
      continue;
    }

    assert.equal(method, expectedRestrictionMethod(testCase.restrictions), testCase.name);
    assert.doesNotMatch(method!, /\n(?! {12})\S/);
    assert.doesNotMatch(source, /GetMinPurchaseAge<override>[^\n]*\n(?:CountryCode|PlatformFamily|return)/);
  }
});

test('GetMinPurchaseAge generation is consistent for alternate, static bundle, and dynamic bundle offers', () => {
  const restrictedItem = structuredClone(items[0]);
  restrictedItem.offerRestrictions = { minimumPurchaseAge: 12, blockedCountryCodes: ['CA'], blockedPlatformFamilies: ['Android'] };
  restrictedItem.alternateOffers = [{
    id: 'vip-restricted-alt', verseKey: 'vip_restricted_alt', name: 'VIP Restricted', shortDescription: 'Restricted VIP.', description: 'Restricted VIP access.',
    priceVBucks: 400, iconTexture: 'EntitlementIcons.Icon_VIP', restrictions: { minimumPurchaseAge: 15, blockedCountryCodes: ['GB'], blockedPlatformFamilies: ['iOS'] },
  }, {
    id: 'vip-open-alt', verseKey: 'vip_open_alt', name: 'VIP Open', shortDescription: 'Open VIP.', description: 'Open VIP access.',
    priceVBucks: 450, iconTexture: 'EntitlementIcons.Icon_VIP', restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: [] },
  }];
  const restrictedBundle = { ...bundles[0], restrictions: { minimumPurchaseAge: 0, blockedCountryCodes: ['IR'], blockedPlatformFamilies: ['Xbox'] } };
  const dynamicBundle = { ...restrictedBundle, id: 'dynamic-restricted', verseKey: 'dynamic_restricted', dynamicRemaining: true, items: [{ entitlementId: 'crate', quantity: 1 }] };
  const source = generateVerseCode([restrictedItem, items[1]], [restrictedBundle, dynamicBundle], { ...config, generateStorefrontBinding: false });

  assert.equal(restrictionMethod(source, 'vip_pass_offer'), expectedRestrictionMethod(restrictedItem.offerRestrictions));
  assert.equal(restrictionMethod(source, 'vip_restricted_alt_offer'), expectedRestrictionMethod(restrictedItem.alternateOffers[0].restrictions));
  assert.equal(restrictionMethod(source, 'vip_open_alt_offer'), undefined);
  assert.equal(restrictionMethod(source, 'starter_bundle_offer'), expectedRestrictionMethod(restrictedBundle.restrictions));
  assert.equal(restrictionMethod(source, 'dynamic_restricted_offer'), expectedRestrictionMethod(dynamicBundle.restrictions!));
  assert.equal(restrictionMethod(source, 'dynamic_restricted_dynamic_offer'), expectedRestrictionMethod(dynamicBundle.restrictions!));

  for (const generatedOfferKey of ['vip_pass_offer', 'vip_restricted_alt_offer', 'starter_bundle_offer', 'dynamic_restricted_offer', 'dynamic_restricted_dynamic_offer']) {
    assert.doesNotMatch(restrictionMethod(source, generatedOfferKey)!, /GetMinPurchaseAge<override>[^\n]*\n(?:CountryCode|PlatformFamily|return)/);
  }
});

test('dynamic bundle metadata, price, restrictions, disclosure, and alternate contents share the source configuration', () => {
  const sourceItem = structuredClone(items[1]);
  sourceItem.alternateOffers = [{
    id: 'crate-source-alt', verseKey: 'crate_source_alt', name: 'Source Alternate',
    shortDescription: 'The configured alternate short description.',
    description: 'The configured alternate description.', durationDescription: 'Lasts 3 days after purchase',
    priceVBucks: 2350, iconTexture: 'EntitlementIcons.SourceAlternate',
    restrictions: { minimumPurchaseAge: 16, blockedCountryCodes: ['IR'], blockedPlatformFamilies: ['Windows'] },
  }];
  const restrictions: OfferRestrictions = {
    minimumPurchaseAge: 18,
    blockedCountryCodes: ['IR', 'XX'],
    blockedPlatformFamilies: ['Windows', 'Xbox'],
  };
  const shared = {
    name: 'Configured "Source" Bundle',
    shortDescription: 'An unusual configured short description.',
    description: 'An unusual configured source description.',
    durationDescription: 'Lasts 11 days after purchase',
    priceVBucks: 2350,
    iconTexture: 'EntitlementIcons.ConfiguredSource',
    restrictions,
    items: [{ entitlementId: sourceItem.id, offerVerseKey: 'crate_source_alt', quantity: 1 }],
  };
  const staticBundle: BundleOffer = { ...structuredClone(bundles[0]), ...shared, id: 'static-source', verseKey: 'static_source' };
  const dynamicBundle: BundleOffer = { ...structuredClone(bundles[0]), ...shared, id: 'dynamic-source', verseKey: 'dynamic_source', dynamicRemaining: true };
  const source = generateVerseCode([sourceItem], [staticBundle, dynamicBundle], { ...config, generateStorefrontBinding: false });
  const staticBlock = offerClassBlock(source, 'static_source_offer');
  const dynamicBlock = offerClassBlock(source, 'dynamic_source_dynamic_offer');

  assert.match(staticBlock, /Name<override>:message = ManagedEntitlementInfo\.StaticSource\.Name/);
  assert.match(dynamicBlock, /Name<override>:message = ManagedEntitlementInfo\.DynamicSource\.Name/);
  assert.match(staticBlock, /Description<override>:message = ManagedEntitlementInfo\.StaticSource\.Description/);
  assert.match(dynamicBlock, /Description<override>:message = ManagedEntitlementInfo\.DynamicSource\.Description/);
  assert.match(staticBlock, /ShortDescription<override>:message = ManagedEntitlementInfo\.StaticSource\.ShortDescription/);
  assert.match(dynamicBlock, /ShortDescription<override>:message = ManagedEntitlementInfo\.DynamicSource\.ShortDescription/);
  assert.match(staticBlock, /Icon<override>:texture = EntitlementIcons\.ConfiguredSource/);
  assert.match(dynamicBlock, /Icon<override>:texture = EntitlementIcons\.ConfiguredSource/);
  assert.match(staticBlock, /Price<override>:price_dimension = MakePriceVBucks\(ManagedTransactionPrices\.static_source_price\)/);
  assert.match(dynamicBlock, /Price<override>:price_dimension = MakePriceVBucks\(ManagedTransactionPrices\.dynamic_source_price\)/);
  assert.match(staticBlock, /Offers<override>:\[\]tuple\(offer, int\) = array\{\(crate_source_alt_offer\{\}, 1\)\}/);
  assert.match(dynamicBlock, /Offers<override>:\[\]tuple\(offer, int\) = array\{\}/);
  assert.equal(restrictionMethod(source, 'static_source_offer'), expectedRestrictionMethod(restrictions));
  assert.equal(restrictionMethod(source, 'dynamic_source_dynamic_offer'), expectedRestrictionMethod(restrictions));
  assert.match(metadataDescription(source, 'static_source'), /An unusual configured source description\.\\nDuration: Lasts 11 days after purchase\\nOdds: Mystery Crate: Common: 75%, Rare: 25%/);
  assert.match(metadataDescription(source, 'dynamic_source'), /An unusual configured source description\.\\nDuration: Lasts 11 days after purchase\\nOdds: Mystery Crate: Common: 75%, Rare: 25%/);

  const dynamicPurchase = generatedFunctionBlock(source, 'ExecuteDynamicPurchaseDynamicSource');
  assert.match(dynamicPurchase, /DynamicOffer := ManagedOffers\.dynamic_source_dynamic_offer\{Offers := array\{\(ManagedOffers\.crate_source_alt_offer\{\}, RemainingCount\)\}\}/);
  assert.doesNotMatch(source, /RestrictPaidRandomItems|RestrictDirectPromptsToPurchase/);

  const noOddsItem = structuredClone(sourceItem);
  noOddsItem.id = 'crate-no-odds';
  noOddsItem.verseKey = 'crate_no_odds';
  noOddsItem.flags.paidRandomItemOdds = '';
  noOddsItem.alternateOffers = undefined;
  const noOddsBundle: BundleOffer = {
    ...structuredClone(dynamicBundle), id: 'dynamic-no-odds', verseKey: 'dynamic_no_odds',
    items: [{ entitlementId: noOddsItem.id, quantity: 1 }],
  };
  const noOddsSource = generateVerseCode([noOddsItem], [noOddsBundle], { ...config, generateStorefrontBinding: false });
  assert.doesNotMatch(metadataDescription(noOddsSource, noOddsBundle.verseKey), /Odds:/);
});

test('dynamic restrictions cover every country, platform, and age combination without no-op overrides', () => {
  const cases: Array<{ name: string; restrictions?: OfferRestrictions }> = [
    { name: 'none' },
    { name: 'country', restrictions: { blockedCountryCodes: ['IR'], blockedPlatformFamilies: [] } },
    { name: 'platform', restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: ['Windows'] } },
    { name: 'age', restrictions: { minimumPurchaseAge: 17, blockedCountryCodes: [], blockedPlatformFamilies: [] } },
    { name: 'country-platform', restrictions: { blockedCountryCodes: ['IR'], blockedPlatformFamilies: ['Windows'] } },
    { name: 'country-age', restrictions: { minimumPurchaseAge: 13, blockedCountryCodes: ['IR'], blockedPlatformFamilies: [] } },
    { name: 'platform-age', restrictions: { minimumPurchaseAge: 16, blockedCountryCodes: [], blockedPlatformFamilies: ['Windows'] } },
    { name: 'country-platform-age', restrictions: { minimumPurchaseAge: 18, blockedCountryCodes: ['IR', 'XX'], blockedPlatformFamilies: ['Windows', 'Xbox'] } },
    { name: 'zero-age-country-platform', restrictions: { minimumPurchaseAge: 0, blockedCountryCodes: ['CC'], blockedPlatformFamilies: ['Nintendo'] } },
    { name: 'empty-object', restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: [] } },
  ];

  for (const testCase of cases) {
    const staticBundle: BundleOffer = {
      ...structuredClone(bundles[0]), id: `static-restriction-${testCase.name}`, verseKey: `static_restriction_${testCase.name}`,
      restrictions: testCase.restrictions, items: [{ entitlementId: 'crate', quantity: 1 }],
    };
    const dynamicBundle: BundleOffer = {
      ...structuredClone(staticBundle), id: `dynamic-restriction-${testCase.name}`, verseKey: `dynamic_restriction_${testCase.name}`, dynamicRemaining: true,
    };
    const source = generateVerseCode(items, [staticBundle, dynamicBundle], { ...config, generateStorefrontBinding: false });
    const expected = testCase.restrictions && (
      testCase.restrictions.minimumPurchaseAge !== undefined
      || testCase.restrictions.blockedCountryCodes.length > 0
      || testCase.restrictions.blockedPlatformFamilies.length > 0
    ) ? expectedRestrictionMethod(testCase.restrictions) : undefined;
    assert.equal(restrictionMethod(source, staticBundle.verseKey + '_offer'), expected, testCase.name);
    assert.equal(restrictionMethod(source, dynamicBundle.verseKey + '_dynamic_offer'), expected, testCase.name);
  }
});

test('validator does not inspect paid random disclosure format', () => {
  const randomOnly = structuredClone(items);
  randomOnly[1].flags.paidRandomItemOdds = 'Outcome table supplied by the game UI';
  const issues = validateEntireProject(randomOnly, bundles, config);
  assert.equal(issues.some(issue => issue.ruleName === 'random_item_odds'), false);
  assert.deepEqual(issues.filter(issue => issue.severity === 'error'), []);
});

test('validator still reports restricted copy and Pascal symbol collisions', () => {
  const invalid = structuredClone(items);
  invalid[0].name = 'XP Booster';
  invalid[1].flags.paidRandomItemOdds = 'Common: 60%, Rare: 30%';
  invalid[1].verseKey = 'vip__pass';
  const rules = validateEntireProject(invalid, bundles, config).map(issue => issue.ruleName);
  assert.ok(rules.includes('restricted_monetization_term'));
  assert.ok(rules.includes('generated_symbol_unique'));
  const termIssue = validateEntireProject(invalid, bundles, config).find(issue => issue.ruleName === 'restricted_monetization_term');
  assert.equal(termIssue?.severity, 'warning');
  assert.equal(toPascalCase('vip__pass'), 'VipPass');
});

test('moderation word checking flags common risk categories without blocking creation', () => {
  const flagged = structuredClone(items);
  flagged[0].name = 'F.u.c.k Casino Pass';
  flagged[0].shortDescription = 'Join my Discord for a cash prize.';
  flagged[0].description = 'Includes sexual gore, cocaine, and a guaranteed win.';

  const issues = validateEntireProject(flagged, bundles, config);
  const moderationIssues = issues.filter(issue => issue.ruleName.startsWith('moderation_'));
  const moderationRules = moderationIssues.map(issue => issue.ruleName);

  assert.ok(moderationRules.includes('moderation_profanity'));
  assert.ok(moderationRules.includes('moderation_sexual_content'));
  assert.ok(moderationRules.includes('moderation_violence_or_self_harm'));
  assert.ok(moderationRules.includes('moderation_drugs_or_alcohol'));
  assert.ok(moderationRules.includes('moderation_gambling'));
  assert.ok(moderationRules.includes('moderation_deceptive_or_real_world_value'));
  assert.ok(moderationRules.includes('moderation_external_contact'));
  assert.ok(moderationIssues.every(issue => issue.severity === 'warning'));
  assert.ok(moderationIssues.every(issue => /does not block entitlement creation/i.test(issue.message)));
  assert.deepEqual(issues.filter(issue => issue.severity === 'error'), []);
});

test('moderation word checking deduplicates categories and respects word boundaries', () => {
  const reviewed = structuredClone(items);
  reviewed[0].name = 'Classic Assignment';
  reviewed[0].description = 'A class assignment with no player-facing profanity.';
  let issues = validateEntireProject(reviewed, bundles, config);
  assert.equal(issues.some(issue => issue.ruleName === 'moderation_profanity'), false);

  reviewed[0].description = 'Sh1t and bullshit are both present.';
  issues = validateEntireProject(reviewed, bundles, config);
  assert.equal(issues.filter(issue => issue.ruleName === 'moderation_profanity').length, 1);
});

test('starter presets are broad entitlement categories rather than gameplay examples', () => {
  assert.deepEqual(DEFAULT_PRESETS.map(preset => preset.presetTitle), [
    'Durable entitlement',
    'Consumable entitlement',
    'Time-limited entitlement',
    'Paid random item',
    'Access entitlement',
  ]);
  assert.ok(DEFAULT_PRESETS.every(preset => !/strength|cash|backpack|crate|vip/i.test(`${preset.name} ${preset.presetDescription}`)));
  assert.equal(DEFAULT_PRESETS.find(preset => preset.flags?.paidRandomItem)?.flags?.paidRandomItemOdds, '');
});

test('restriction pickers use the complete ISO country set and official Epic platform IDs', () => {
  assert.equal(COUNTRY_CODE_OPTIONS.length, 249);
  assert.deepEqual(EPIC_PLATFORM_FAMILIES, ['Android', 'iOS', 'macOS', 'Nintendo', 'PlayStation', 'Windows', 'Xbox', 'Luna', 'GeForceNow']);
  const invalid = structuredClone(items);
  invalid[0].offerRestrictions = { blockedCountryCodes: ['ZZ'], blockedPlatformFamilies: ['Steam'] };
  const rules = validateEntireProject(invalid, bundles, config).map(issue => issue.ruleName);
  assert.ok(rules.includes('country_code'));
  assert.ok(rules.includes('platform_family'));
});

test('dynamic remaining bundles are represented and validated', () => {
  const dynamic: BundleOffer = { ...bundles[0], id: 'dynamic', verseKey: 'dynamic_bundle', dynamicRemaining: true, items: [{ entitlementId: 'crate', quantity: 1 }] };
  const source = generateVerseCode(items, [dynamic], config);
  assert.match(source, /dynamic_bundle_dynamic_offer<public>/);
  assert.equal(restrictionMethod(source, 'dynamic_bundle_offer'), undefined);
  assert.equal(restrictionMethod(source, 'dynamic_bundle_dynamic_offer'), undefined);
  const dynamicBody = generatedFunctionBlock(source, 'ExecuteDynamicPurchaseDynamicBundle');
  assert.match(dynamicBody, /MaxCount := ManagedEntitlements\.mystery_crate_entitlement\{\}\.MaxCount/);
  assert.match(dynamicBody, /var RemainingCount:int = MaxCount - OwnedCount/);
  assert.match(dynamicBody, /if \(RemainingCount < 0\):\n            set RemainingCount = 0/);
  assert.doesNotMatch(dynamicBody, /RemainingCount := 10 - OwnedCount/);
  assert.deepEqual(validateEntireProject(items, [dynamic], config).filter(issue => issue.severity === 'error'), []);
});

test('batch reconciliation uses one base query and signals every managed entitlement for representative project sizes', () => {
  const makeFixture = (count: number): EntitlementItem[] => Array.from({ length: count }, (_, index) => {
    const template = structuredClone(items[index % items.length]);
    return {
      ...template,
      id: `reconciliation-${index}`,
      verseKey: `reconciliation_${index}`,
      name: `Reconciliation ${index}`,
      maxCount: template.itemType === 'durable' ? 1 : template.maxCount,
      alternateOffers: undefined,
    };
  });

  for (const count of [1, 5, 20]) {
    const fixture = makeFixture(count);
    const reconciliation = generatedFunctionBlock(generateVerseCode(fixture, [], config), 'ReconcilePlayerEntitlements');
    assert.equal((reconciliation.match(/GetPurchasedEntitlements\(/g) ?? []).length, 1, `${count} entitlements should use one Marketplace query`);
    assert.equal((reconciliation.match(/_ReconciledSignal\.Signal\(/g) ?? []).length, count, `${count} entitlements should signal every reconciled event`);
    assert.equal((reconciliation.match(/\[Purchase\(0\)\]/g) ?? []).length, count, `${count} entitlements should classify every managed subtype`);
  }
});

test('batch reconciliation keeps legacy stable keys when display names change', () => {
  const legacy = structuredClone(items[0]);
  legacy.verseKey = 'starter_bundle2213124124';
  legacy.name = 'Renamed after migration';
  const reconciliation = generatedFunctionBlock(generateVerseCode([legacy], [], config), 'ReconcilePlayerEntitlements');
  assert.match(reconciliation, /if \(ManagedEntitlements\.starter_bundle2213124124_entitlement\[Purchase\(0\)\]\):/);
  assert.match(reconciliation, /StarterBundle2213124124_ReconciledSignal\.Signal/);
  assert.doesNotMatch(reconciliation, /RenamedAfterMigration|Renamed after migration/);
});

test('dynamic remaining quantity reads the generated MaxCount and handles durable, consumable, paid-random, and auto-consume cases', () => {
  const cases: EntitlementItem[] = [
    structuredClone(items[0]),
    structuredClone(items[1]),
    { ...structuredClone(items[1]), maxCount: 7, autoConsume: false },
    { ...structuredClone(items[1]), maxCount: 10_000_000, autoConsume: false },
  ];
  for (const item of cases) {
    const dynamic: BundleOffer = {
      ...structuredClone(bundles[0]),
      id: `dynamic-${item.id}`,
      verseKey: `dynamic_${item.verseKey}`,
      name: `Dynamic ${item.name}`,
      dynamicRemaining: true,
      items: [{ entitlementId: item.id, quantity: 1 }],
    };
    const source = generateVerseCode([item], [dynamic], config);
    const body = generatedFunctionBlock(source, `ExecuteDynamicPurchaseDynamic${toPascalCase(item.verseKey)}`);
    const configuredMaxCount = item.itemType === 'durable' ? 1 : item.maxCount;
    assert.match(source, new RegExp(`${item.verseKey}_entitlement<public>[\\s\\S]+MaxCount<override>:int = ${configuredMaxCount}`));
    assert.match(body, new RegExp(`MaxCount := ManagedEntitlements\\.${item.verseKey}_entitlement\\{\\}\\.MaxCount`));
    assert.match(body, /if \(RemainingCount < 0\):\n            set RemainingCount = 0/);
    assert.match(body, /if \(RemainingCount > 0\):[\s\S]+ExecutePurchase\(Player, DynamicOffer/);
    assert.match(body, /else:[\s\S]+ReleaseMarketplaceUI\(Player\)/);
  }

  const shared = { ...structuredClone(items[1]), maxCount: 7, autoConsume: false };
  const sharedBundles: BundleOffer[] = [1, 2].map(index => ({
    ...structuredClone(bundles[0]),
    id: `shared-dynamic-${index}`,
    verseKey: `shared_dynamic_${index}`,
    name: `Shared Dynamic ${index}`,
    dynamicRemaining: true,
    items: [{ entitlementId: shared.id, quantity: 1 }],
  }));
  const sharedSource = generateVerseCode([shared], sharedBundles, config);
  for (const bundle of sharedBundles) {
    const body = generatedFunctionBlock(sharedSource, `ExecuteDynamicPurchase${toPascalCase(bundle.verseKey)}`);
    assert.match(body, /MaxCount := ManagedEntitlements\.mystery_crate_entitlement\{\}\.MaxCount/);
  }
});

test('dynamic remaining bundles preserve multi-item static contents while rejecting unsupported dynamic shapes', () => {
  const sourceItem = structuredClone(items[1]);
  sourceItem.alternateOffers = [{
    id: 'crate-content-alt', verseKey: 'crate_content_alt', name: 'Content Alternate',
    shortDescription: 'Alternate content.', description: 'Alternate content description.', priceVBucks: 150,
    iconTexture: 'EntitlementIcons.ContentAlternate', restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: [] },
  }];
  const staticMulti: BundleOffer = {
    ...structuredClone(bundles[0]), id: 'static-multi-content', verseKey: 'static_multi_content',
    items: [{ entitlementId: 'vip', quantity: 1 }, { entitlementId: sourceItem.id, offerVerseKey: 'crate_content_alt', quantity: 2 }],
  };
  const supportedDynamic: BundleOffer = {
    ...structuredClone(bundles[0]), id: 'supported-dynamic-content', verseKey: 'supported_dynamic_content', dynamicRemaining: true,
    items: [{ entitlementId: sourceItem.id, offerVerseKey: 'crate_content_alt', quantity: 1 }],
  };
  const unsupportedDynamic: BundleOffer = {
    ...structuredClone(staticMulti), id: 'unsupported-dynamic-content', verseKey: 'unsupported_dynamic_content', dynamicRemaining: true,
  };
  const source = generateVerseCode([items[0], sourceItem], [staticMulti, supportedDynamic, unsupportedDynamic], { ...config, generateStorefrontBinding: false });
  const staticBlock = offerClassBlock(source, 'static_multi_content_offer');
  assert.match(staticBlock, /\(vip_pass_offer\{\}, 1\)/);
  assert.match(staticBlock, /\(crate_content_alt_offer\{\}, 2\)/);

  const dynamicPurchase = generatedFunctionBlock(source, 'ExecuteDynamicPurchaseSupportedDynamicContent');
  assert.match(dynamicPurchase, /DynamicOffer := ManagedOffers\.supported_dynamic_content_dynamic_offer\{Offers := array\{\(ManagedOffers\.crate_content_alt_offer\{\}, RemainingCount\)\}\}/);
  assert.doesNotMatch(source, /unsupported_dynamic_content_dynamic_offer<public>/);
  assert.match(source, /OpenUnsupportedDynamicContentPurchase<public>\(Player:player\):void =\n        Acquired := TryAcquireMarketplaceUI\(Player\)\n        if \(Acquired\?\):\n            LogError\("Starter Bundle has an invalid dynamic remaining configuration\."\)\n            ReleaseMarketplaceUI\(Player\)/);

  const errors = validateEntireProject([items[0], sourceItem], [unsupportedDynamic], config).filter(issue => issue.severity === 'error');
  assert.ok(errors.some(issue => issue.ruleName === 'dynamic_bundle_shape'));
  assert.ok(validateEntireProject([items[0], sourceItem], [{ ...supportedDynamic, items: [{ entitlementId: sourceItem.id, quantity: 2 }] }], config).some(issue => issue.ruleName === 'dynamic_bundle_quantity'));
});

test('dynamic remaining bundles are direct-purchase-only and storefronts exclude them', () => {
  const dynamic: BundleOffer = { ...bundles[0], id: 'dynamic-storefront', verseKey: 'dynamic_storefront', dynamicRemaining: true, items: [{ entitlementId: 'crate', quantity: 1 }] };
  const group: OfferDisplayGroup = { id: 'dynamic-storefront-group', verseKey: 'dynamic_storefront_group', name: 'Dynamic Storefront', generateTriggerBinding: false, entries: [{ bundleId: dynamic.id }] };
  const issues = validateEntireProject(items, [dynamic], config, [group]);
  assert.ok(issues.some(issue => issue.ruleName === 'dynamic_bundle_storefront_unsupported'));

  const source = generateVerseCode(items, [dynamic], config, []);
  assert.match(source, /ShowAllOffers\(Player:player\)<suspends>:void =\n        ExecuteStorefront\(Player, array\{ManagedOffers\.vip_pass_offer\{\}, ManagedOffers\.mystery_crate_offer\{\}\}, AllOffersStoreTitle\)/);
  assert.doesNotMatch(source, /ExecuteStorefront\(Player, array\{ManagedOffers\.dynamic_storefront_offer\{\}/);
});

test('nested bundles carry paid-random disclosures through every containing offer', () => {
  const randomBundle: BundleOffer = { ...bundles[0], id: 'random-child', verseKey: 'random_child', items: [{ entitlementId: 'crate', quantity: 1 }, { entitlementId: 'vip', quantity: 1 }] };
  const parent: BundleOffer = { ...bundles[0], id: 'random-parent', verseKey: 'random_parent', name: 'Parent Bundle', description: 'Contains the child bundle.', items: [{ bundleId: 'random-child', quantity: 1 }, { entitlementId: 'crate', quantity: 1 }] };
  const source = generateVerseCode(items, [randomBundle, parent], config);
  assert.ok(source.includes('Description<public><localizes>:message = "Contains the child bundle.\\nOdds: Mystery Crate: Common: 75%, Rare: 25%"'));
  assert.deepEqual(validateEntireProject(items, [randomBundle, parent], config).filter(issue => issue.severity === 'error'), []);
});

test('managed imports accept supported schemas and reject ambiguous or future data', () => {
  for (const schemaVersion of [2, 3, 4]) {
    const parsed = parseManagedData({ schemaVersion, entitlements: items, bundles });
    assert.equal(parsed.entitlements.length, 2);
    assert.equal(parsed.bundles.length, 1);
    assert.deepEqual(parsed.offerDisplayGroups, []);
  }
  assert.throws(() => parseManagedData({ entitlements: items, bundles }), /schemaVersion/);
  assert.throws(() => parseManagedData({ schemaVersion: 999, entitlements: items, bundles }), /schemaVersion/);
});

test('focused offer displays generate titled storefronts without becoming bundles', () => {
  const groups: OfferDisplayGroup[] = [{
    id: 'coin-store', verseKey: 'coin_store', name: 'Coin Store', generateTriggerBinding: true,
    entries: [{ entitlementId: 'vip' }, { bundleId: 'starter' }],
  }];
  const source = generateVerseCode(items, bundles, config, groups);
  assert.match(source, /CoinStore_OpenTriggers : \[\]trigger_device/);
  assert.doesNotMatch(source, /ShowCoinStore<public>\(Player:player\)<suspends>:void/);
  assert.match(source, /ShowCoinStoreOffers\(Player:player\)<suspends>:void/);
  assert.match(source, /ShowCoinStoreOffers\(Player:player\)<suspends>:void =\n        ExecuteStorefront\(Player, array\{ManagedOffers\.vip_pass_offer\{\}, ManagedOffers\.starter_bundle_offer\{\}\}, CoinStoreTitle\)/);
  assert.match(source, /OpenCoinStore<public>\(Player:player\):void/);
  assert.match(source, /TriggeredEvent\.Subscribe\(OnCoinStoreTriggerActivated\)/);
  assert.doesNotMatch(source, /OnCoinStoreStoreTriggerActivated/);
  assert.doesNotMatch(source, /coin_store_offer<public> := class\(bundle_offer\)/);
  assert.deepEqual(validateEntireProject(items, bundles, config, groups).filter(issue => issue.severity === 'error'), []);
  const parsed = parseVerseCode(source);
  assert.deepEqual(parsed.offerDisplayGroups, groups);
});

test('duplicating a configured offer regenerates every global identity and compiles once per path', () => {
  const configured = structuredClone(items[0]);
  configured.offerRestrictions = { minimumPurchaseAge: 13, blockedCountryCodes: ['CA'], blockedPlatformFamilies: ['Android'] };
  configured.alternateOffers = [{
    id: 'vip-mobile', verseKey: 'vip_mobile', name: 'VIP Mobile', shortDescription: 'Mobile VIP.',
    description: 'Mobile-specific VIP offer.', priceVBucks: 400, iconTexture: 'EntitlementIcons.Icon_VIP',
    restrictions: { blockedCountryCodes: ['US'], blockedPlatformFamilies: ['Windows'] },
  }];
  configured.triggers = { generateTriggerBinding: true, generateButtonBinding: true };
  let id = 0;
  const copy = duplicateEntitlement(configured, [configured, items[1]], bundles, () => `id-${++id}`);

  assert.notEqual(copy.id, configured.id);
  assert.notEqual(copy.verseKey, configured.verseKey);
  assert.notEqual(copy.alternateOffers![0].id, configured.alternateOffers[0].id);
  assert.notEqual(copy.alternateOffers![0].verseKey, configured.alternateOffers[0].verseKey);
  assert.deepEqual(copy.triggers, configured.triggers);
  assert.notEqual(copy.alternateOffers![0].restrictions.blockedCountryCodes, configured.alternateOffers[0].restrictions.blockedCountryCodes);

  const complete = [configured, items[1], copy];
  assert.deepEqual(validateEntireProject(complete, bundles, config).filter(issue => issue.severity === 'error'), []);
  const source = generateVerseCode(complete, bundles, config);
  assert.match(source, new RegExp(`${copy.alternateOffers![0].verseKey}_offer<public>`));
});

test('validator rejects offer keys and alternate IDs reused anywhere in the project', () => {
  const invalid = structuredClone(items);
  invalid[0].alternateOffers = [{
    id: 'shared-id', verseKey: 'shared_offer', name: 'Shared A', shortDescription: 'A', description: 'A', priceVBucks: 100,
    iconTexture: 'EntitlementIcons.Icon_VIP', restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: [] },
  }];
  invalid[1].alternateOffers = [{
    id: 'shared-id', verseKey: 'shared_offer', name: 'Shared B', shortDescription: 'B', description: 'B', priceVBucks: 100,
    iconTexture: 'EntitlementIcons.MysteryCrate', restrictions: { blockedCountryCodes: [], blockedPlatformFamilies: [] },
  }];
  const rules = validateEntireProject(invalid, bundles, config).map(issue => issue.ruleName);
  assert.ok(rules.includes('offer_identifier_unique'));
  assert.ok(rules.includes('alternate_offer_id_unique'));
});

test('curly braces in creator text are escaped so Verse never interpolates them', () => {
  const braced: EntitlementItem = { ...items[0], name: 'Gold {Pack}', shortDescription: 'Get {Amount} gold', description: 'Contains {Amount} gold.' };
  const source = generateVerseCode([braced], [], config, { allOffers: [{ entitlementId: braced.id }], focused: [] }, []);
  const creatorTextLines = source.split('\n').filter(line => !line.trimStart().startsWith('#') && /Gold|Amount/.test(line));
  assert.ok(creatorTextLines.length >= 3);
  assert.ok(creatorTextLines.some(line => line.includes('"Gold \\{Pack\\}"')));
  for (const line of creatorTextLines) assert.doesNotMatch(line, /(?<!\\)\{(?:Pack|Amount)/, `unescaped brace in ${line}`);
  // The manifest keeps the original text so the catalog round-trips unchanged.
  assert.equal(parseVerseCode(source).entitlements[0]?.name, 'Gold {Pack}');
});

test('late debit observations survive the alarm and cannot settle into another visit', () => {
  for (const autoConsume of [true, false]) {
    const source = generateVerseCode([{ ...items[1], autoConsume }], [], config);
    const block = (name: string) => generatedFunctionBlock(source, name + '(Player:player');
    const alarm = block('CheckMysteryCrateConsumeIntent');
    assert.match(alarm, /Sleep\(30\.0\)[\s\S]*Request\(0\) = RequestId[\s\S]*WarnPendingDebit/);
    assert.doesNotMatch(alarm, /Remove|set |Emit/);
    assert.match(block('OnPlayerRemoved'), /HoldMysteryCrateConsumeIntents\(Player\)/);
    assert.match(block('HoldMysteryCrateConsumeIntents'), /WarnPendingDebit/);
    assert.doesNotMatch(source, /ClearMysteryCrateConsumeIntents|NextConsumeRequestIds/);
    assert.match(block('QueueMysteryCrateConsumeIntent'), /First\(0\) < Visit[\s\S]*return 0[\s\S]*set TransactionSequence \+= 1/);
    assert.match(block('RecordMysteryCrateConsumeDelta'), /RequestId <= Visit/);
    assert.match(block('ConfirmMysteryCrateConsumeIntent'), /not IsCurrentVisit\[Player, Visit\] or RequestId < Visit[\s\S]*true, BufferedMatched[\s\S]*else:[\s\S]*EmitMysteryCrateConsumed/);
    const consume = generatedFunctionBlock(source, 'ConsumeMysteryCrate<public>');
    assert.match(consume, /RequestId <= 0[\s\S]*return false[\s\S]*ConsumeEntitlement/);
  }
});

test('project output is byte-stable outside the reviewed generator changes', () => {
  // SHA-256 from release add0f1f and the complete reviewed output, respectively.
  const goldens = {
    adopted: {
      releaseOutsideChanges: '0f8e95cb1222b4ab342bdf486b97b423d6de33e3f8ffbccbcf5bc1a18a3932ed',
      reviewedOutput: '5f45704d95e60fd1d203d0c30a3d580ac9f166a93a4ad0cbe165b82bcdc3da6c',
    },
    complex: {
      releaseOutsideChanges: '0cb937d2fb5c6a1f93af9d56018ab7862b71095365f8a1e913b36422146bbd72',
      reviewedOutput: 'c96a6686fbc6d2600090868e29550d069dc6b19254c5aa8fefe89725cffce41b',
    },
    mixed: {
      releaseOutsideChanges: '1ccaf4152eaaabbb057cfc2174f3de42d2b0ecc50ea9834323d4deb2211d58ce',
      reviewedOutput: '15f2e5d89da32d6f2b26f04bd14b2fd5ee21a96a9bdec02f9ca188b9770d4374',
    },
    publicApi: {
      releaseOutsideChanges: '495d031a4febeeb05a22402c696177d9d61b6709487c5c0f1748e64532997e42',
      reviewedOutput: 'fddd678a6319996ce52d097271b5143621f79504d2afa87f024b6096d709641f',
    },
  };
  const sources = goldenSources();
  for (const name of Object.keys(sources) as (keyof typeof sources)[]) {
    assert.equal(fingerprint(unchangedOutput(sources[name])), goldens[name].releaseOutsideChanges, name);
    assert.equal(fingerprint(sources[name]), goldens[name].reviewedOutput, name);
  }
});

test('one debit at a time, with no inherited delta or reentrant lost update', () => {
  const source = generateVerseCode(items, bundles, config);
  const block = (name: string) => generatedFunctionBlock(source, name + '(Player:player');
  assert.match(block('QueueMysteryCrateConsumeIntent'), /Pending.Length > 0[\s\S]*return 0[\s\S]*TransactionSequence \+= 1/);
  assert.match(block('OnEntitlementsChanged'), /Cutoff := TransactionSequence[\s\S]*for \(EntitlementChange[\s\S]*ProcessMysteryCrateRemoval[\s\S]*RecordMysteryCrateConsumeDelta\(Player, 0 - EntitlementChange.Change, Cutoff\)/);
  assert.match(block('RecordMysteryCrateConsumeDelta'), /RequestId <= Visit or RequestId > Cutoff[\s\S]*return[\s\S]*MatchedNow/);
  for (const name of ['RecordMysteryCrateConsumeDelta', 'ConfirmMysteryCrateConsumeIntent']) {
    const handler = block(name);
    const write = handler.indexOf('if (set MysteryCrate_PendingConsumeIntents[Player] = Updated):');
    assert.ok(write > 0 && handler.indexOf('EmitMysteryCrateConsumed') > write);
    assert.equal(handler.lastIndexOf('set MysteryCrate_PendingConsumeIntents'), write + 4);
  }
});

test('auto-use waits behind a debit only within this visit and flags held inventory without spending it', () => {
  const source = generateVerseCode([...items, { ...items[1], id: 'stored', verseKey: 'stored', autoConsume: false }], bundles, config);
  const auto = generatedFunctionBlock(source, 'AutoConsumeMysteryCrate(Player:player');
  assert.match(auto, /Visit := CurrentVisit\(Player\)\n        Sleep\(0\.0\)[\s\S]+for \(Attempt := 0\.\.12\):\n            if \(not IsCurrentVisit\[Player, Visit\]\):\n                return/);
  assert.match(auto, /Pending.Length > 0[\s\S]*Sleep\(0\.25\)[\s\S]*else:\n                Result := ConsumeMysteryCrate\(Player, Quantity\)/);
  assert.match(auto, /if \(not Result\?\):\n                    LogWarning[\s\S]*return\n        LogWarning/);
  const reconcile = generatedFunctionBlock(source, 'ReconcilePlayerEntitlements(Player:player');
  assert.match(reconcile, /if \(MysteryCrateOwnedCount > 0\):\n            LogWarning\("MysteryCrate held/);
  assert.doesNotMatch(reconcile, /Stored held|Consume\w+\(|_ConsumedSignal|_GrantedSignal/);
  assert.doesNotMatch(source, /AutoConsumeStored/);
});

test('visit-bound inventory and UI ignore stale callbacks, reads and closes', () => {
  const fill: BundleOffer = { ...bundles[0], dynamicRemaining: true, items: [{ entitlementId: 'crate', quantity: 1 }] };
  const source = generateVerseCode(items, [fill], config);
  const block = (name: string) => generatedFunctionBlock(source, name + '(Player:player');
  const colliding = { ...config, infoModuleName: config.deviceClassName + '_inventory_listener' };
  assert.ok(validateEntireProject(items, [], colliding).some(issue =>
    issue.ruleName === 'generated_symbol_unique' && issue.message.includes(colliding.infoModuleName)));
  assert.throws(() => generateVerseCode(items, [], colliding), /conflicts/);
  assert.match(block('OnPlayerAdded'), /ListenerVisit := TransactionSequence[\s\S]*Subscribe\(Listener.OnChange\)/);
  assert.match(source, /OwnerDevice\.OnEntitlementsChanged\(Player, Changes, ListenerVisit\)/);
  assert.match(block('OnEntitlementsChanged'), /not IsCurrentVisit\[Player, Visit\][\s\S]*ChangeVersion\(Player\) \+ 1[\s\S]*for \(EntitlementChange/);
  const reconcile = block('ReconcilePlayerEntitlements');
  assert.match(reconcile, /Version := ChangeVersion\(Player\)[\s\S]*GetPurchasedEntitlements[\s\S]*not IsCurrentVisit\[Player, Visit\][\s\S]*Version <> ChangeVersion\(Player\)/);
  assert.match(reconcile, /Retries > 0[\s\S]*Sleep\(0\.25\)[\s\S]*IsCurrentVisit\[Player, Visit\][\s\S]*ReconcilePlayerEntitlements\(Player, Retries - 1\)[\s\S]*LogWarning[\s\S]*return[\s\S]*_ReconciledSignal/);
  assert.match(block('ExecuteDynamicPurchaseStarterBundle'), /GetPurchasedEntitlements[\s\S]*not IsCurrentVisit\[Player, Visit\][\s\S]*return[\s\S]*Version <> ChangeVersion\(Player\)[\s\S]*ReleaseMarketplaceUI[\s\S]*return[\s\S]*ExecutePurchase/);
  assert.match(block('TryAcquireMarketplaceUI'), /not IsCurrentVisit\[[^\n]+\n            return false/);
  for (const name of ['ExecutePurchase', 'ExecuteStorefront']) {
    assert.doesNotMatch(block(name), /Sleep\(|race:/);
    assert.match(block(name), /if \(IsCurrentVisit\[Player, Visit\]\):\n            ReleaseMarketplaceUI\(Player\)/);
  }
});

test('unsettled debits report both observations with debug off, without player identity', () => {
  for (const autoConsume of [true, false]) {
    const source = generateVerseCode([{ ...items[1], autoConsume }], [], config);
    const warning = generatedFunctionBlock(source, 'WarnPendingDebit(Item:string');
    assert.match(warning, /if \(Request\(2\)\?\) then "confirmed" else "waiting"/);
    assert.match(warning, /LogWarning\("[^"]*request=\{Request\(0\)\} native=\{NativeState\} remaining=\{Request\(1\)\} buffered=\{Request\(3\)\}/);
    assert.doesNotMatch(warning, /EnableDebugLogging|Player/);
    for (const [fn, reason] of [
      ['OnEnd<override>', 'device end'],
      ['HoldMysteryCrateConsumeIntents(Player:player', 'leave'],
      ['CheckMysteryCrateConsumeIntent(Player:player', '30s'],
    ]) {
      const request = reason === 'device end' ? 'MysteryCrateRequest' : 'Request';
      assert.ok(generatedFunctionBlock(source, fn).includes(`WarnPendingDebit("MysteryCrate", "${reason}", ${request})`));
    }
    for (const fn of ['RecordMysteryCrateConsumeDelta', 'ConfirmMysteryCrateConsumeIntent']) {
      assert.match(generatedFunctionBlock(source, fn + '(Player:player'), /else:\n                LogError\("MysteryCrate settlement write failed request=\{RequestId\}/);
    }
    const emit = generatedFunctionBlock(source, 'EmitMysteryCrateConsumed(Player:player');
    assert.match(emit, /LogDebug\("[^"]*quantity=\{Quantity\} request=\{RequestId\}/);
    assert.match(generatedFunctionBlock(source, 'ConsumeMysteryCrate<public>'), /LogError\("[^"]*returned false[^"]*request=\{RequestId\}/);
  }
});
