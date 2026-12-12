import assert from 'node:assert/strict';
import test from 'node:test';
import { generateVerseCode } from '../src/services/verseGenerator';
import { publicApiBundles, publicApiConfig, publicApiDisplayGroups, publicApiItems } from './public-api-fixture';
import { describeIntegrationContract, transactionCallbackExample } from '../src/services/integrationContract';
import { validateEntireProject } from '../src/services/validator';

function publicDeclarations(source: string): string[] {
  return source.split(/\r?\n/).filter(line => line.includes('<public>')).map(line => line.trim().replace(/ =.*$/, ' = …'));
}

function expectedPublicDeclarations(): string[] {
  const declarations = ['EntitlementIcons<public> := module {}', 'Phase4PublicApiInfo<public> := module:'];
  const metadataKeys = ['AccessPass', 'SeasonPass', 'CoinPack', 'MysteryItem', 'MysteryItemMobile', 'StarterBundle', 'NestedBundle', 'DynamicBundle'];
  for (const key of metadataKeys) declarations.push(`${key}<public> := module:`, 'Name<public><localizes>:message = …', 'Description<public><localizes>:message = …', 'ShortDescription<public><localizes>:message = …');
  declarations.push(
    'Phase4PublicApiEntitlements<public> := module:', 'basic_entitlement<public> := class<abstract><castable>(entitlement){}',
    'access_pass_entitlement<public> := class<concrete>(basic_entitlement):', 'season_pass_entitlement<public> := class<concrete>(basic_entitlement):',
    'coin_pack_entitlement<public> := class<concrete>(basic_entitlement):', 'mystery_item_entitlement<public> := class<concrete>(basic_entitlement):',
    'Phase4PublicApiPrices<public> := module:', 'access_pass_price<public>:float = …', 'season_pass_price<public>:float = …',
    'coin_pack_price<public>:float = …', 'mystery_item_price<public>:float = …', 'mystery_item_mobile_price<public>:float = …',
    'starter_bundle_price<public>:float = …', 'nested_bundle_price<public>:float = …', 'dynamic_bundle_price<public>:float = …',
    'Phase4PublicApiOffers<public> := module:', 'access_pass_offer<public> := class(entitlement_offer):', 'season_pass_offer<public> := class(entitlement_offer):',
    'coin_pack_offer<public> := class(entitlement_offer):', 'mystery_item_offer<public> := class(entitlement_offer):', 'mystery_item_mobile_offer<public> := class(entitlement_offer):',
    'starter_bundle_offer<public> := class(bundle_offer):', 'nested_bundle_offer<public> := class(bundle_offer):', 'dynamic_bundle_offer<public> := class(bundle_offer):',
    'dynamic_bundle_dynamic_offer<public> := class(bundle_offer):',
    'phase4_public_api_device_event_subscription<public> := class:', 'Cancel<public>():void = …',
  );
  for (const stem of ['AccessPass', 'SeasonPass', 'CoinPack', 'MysteryItem']) {
    declarations.push(
      `Await${stem}GrantedEvent<public>()<suspends>:tuple(player, int) = …`, `Await${stem}RemovedEvent<public>()<suspends>:tuple(player, int) = …`, `Await${stem}ReconciledEvent<public>()<suspends>:tuple(player, int) = …`,
      ...['Granted', 'Removed', 'Reconciled'].map(kind => `Subscribe${stem}${kind}Event<public>(Callback(:tuple(player, int)):void):phase4_public_api_device_event_subscription = …`),
    );
    if (stem === 'CoinPack' || stem === 'MysteryItem') declarations.push(`Await${stem}ConsumedEvent<public>()<suspends>:tuple(player, int) = …`, `Subscribe${stem}ConsumedEvent<public>(Callback(:tuple(player, int)):void):phase4_public_api_device_event_subscription = …`);
  }
  declarations.push(
    'GrantAccessPass<public>(Player:player, Quantity:int)<suspends>:logic = …', 'GrantSeasonPass<public>(Player:player, Quantity:int)<suspends>:logic = …',
    'ConsumeCoinPack<public>(Player:player, Quantity:int)<suspends>:logic = …', 'GrantCoinPack<public>(Player:player, Quantity:int)<suspends>:logic = …',
    'ConsumeMysteryItem<public>(Player:player, Quantity:int)<suspends>:logic = …', 'GrantMysteryItem<public>(Player:player, Quantity:int)<suspends>:logic = …',
  );
  for (const stem of ['AccessPass', 'SeasonPass', 'CoinPack', 'MysteryItem']) declarations.push(`Get${stem}Count<public>(Player:player)<suspends>:int = …`, `Has${stem}<public>(Player:player)<suspends>:logic = …`);
  declarations.push(
    'OpenAccessPassPurchase<public>(Player:player):void = …', 'OpenSeasonPassPurchase<public>(Player:player):void = …',
    'OpenCoinPackPurchase<public>(Player:player):void = …', 'OpenMysteryItemPurchase<public>(Player:player):void = …', 'OpenMysteryItemMobilePurchase<public>(Player:player):void = …',
    'OpenStarterBundlePurchase<public>(Player:player):void = …', 'OpenNestedBundlePurchase<public>(Player:player):void = …', 'OpenDynamicBundlePurchase<public>(Player:player):void = …',
    'OpenAllOffersStore<public>(Player:player):void = …', 'OpenCoinStore<public>(Player:player):void = …', 'OpenBundleStore<public>(Player:player):void = …',
  );
  return declarations;
}

test('callback subscriptions preserve await APIs and cancel safely across device lifecycle boundaries', () => {
  const source = generateVerseCode(publicApiItems, publicApiBundles, publicApiConfig, publicApiDisplayGroups);
  assert.match(source, /Cancel<public>\(\):void =\n        if \(not IsCancelled\?\):\n            set IsCancelled = true\n            CancelSignal.Signal\(\)/);
  assert.match(source, /if \(TransactionCallbacksEnded\?\):\n            Subscription.Cancel\(\)\n        else:\n            spawn\{AwaitTransactionCallback/);
  assert.match(source, /if \(Subscription.IsCancelled\? or TransactionCallbacksEnded\?\):\n            return/);
  assert.match(source, /Payload := Source.Await\(\)\n                if \(not Subscription.IsCancelled\? and not TransactionCallbacksEnded\?\):\n                    Callback\(Payload\)/);
  assert.match(source, /Subscription.CancelSignal.Await\(\)\n            TransactionCallbacksEndSignal.Await\(\)/);
  assert.match(source, /OnEnd<override>\(\):void =\n        set TransactionCallbacksEnded = true\n        TransactionCallbacksEndSignal.Signal\(\)/);
  assert.doesNotMatch(source, /\(\s*\w+:event\([^\n]+\)\.Subscribe\(/);
  assert.doesNotMatch(source, /SubscribeAccessPassConsumedEvent/);
});

test('callback contracts, examples, and preserved public identities agree with generated declarations', () => {
  const items = structuredClone(publicApiItems);
  items[0].verseKey = 'renamed_key_221';
  items[0].publicIdentity = { apiStem: 'PublishedAccess221', metadataStem: 'PublishedAccess221', entitlementStem: 'published_access_221', priceStem: 'published_access_221', offerStem: 'published_access_221' };
  const source = generateVerseCode(items, publicApiBundles, publicApiConfig, publicApiDisplayGroups);
  const contract = describeIntegrationContract(publicApiConfig, items, publicApiBundles, { allOffers: [], focused: publicApiDisplayGroups }, 'test');
  const callbacks = contract.entitlements[0].callbackEvents as Record<string, string>;
  assert.equal(callbacks.granted, 'SubscribePublishedAccess221GrantedEvent');
  assert.ok(source.includes(`${callbacks.granted}<public>`));
  assert.doesNotMatch(source, /SubscribeRenamedKey221/);
  assert.match(source, /Offers<override>:\[\]tuple\(offer, int\) = array\{\(published_access_221_offer\{\}, 1\)/);
  assert.match(transactionCallbackExample(items[0], publicApiConfig), /Transactions.SubscribePublishedAccess221GrantedEvent\(OnReward\)/);
  assert.doesNotMatch(transactionCallbackExample(items[0], publicApiConfig), /option\{Transactions.Subscribe/);
  assert.match(transactionCallbackExample({ ...items[2], autoConsume: false }, publicApiConfig), /SubscribeCoinPackConsumedEvent/);
  const immediate = { ...items[2], autoConsume: true };
  assert.match(transactionCallbackExample(immediate, publicApiConfig), /SubscribeCoinPackConsumedEvent/);
});

test('callback handle type names cannot collide with configured modules', () => {
  const config = { ...publicApiConfig, infoModuleName: `${publicApiConfig.deviceClassName}_event_subscription` };
  assert.ok(validateEntireProject(publicApiItems, publicApiBundles, config, publicApiDisplayGroups).some(issue => issue.ruleName === 'generated_symbol_unique'));
  assert.throws(() => generateVerseCode(publicApiItems, publicApiBundles, config, publicApiDisplayGroups), /conflicts/);
});

test('complex generated output has one locked canonical public declaration baseline', () => {
  const source = generateVerseCode(publicApiItems, publicApiBundles, publicApiConfig, publicApiDisplayGroups);
  assert.deepEqual(publicDeclarations(source), expectedPublicDeclarations());
  assert.equal(publicDeclarations(source).length, 114);
  assert.match(source, /phase4_public_api_device := class\(creative_device\):/);
  assert.doesNotMatch(source, /phase4_public_api_device<public>/);
});

test('the generated device is the supported facade and no UEM namespace is emitted', () => {
  const source = generateVerseCode(publicApiItems, publicApiBundles, publicApiConfig, publicApiDisplayGroups);
  const topLevel = source.split(/\r?\n/)
    .filter(line => line.trimStart() === line && line.includes(' :='))
    .map(line => line.trim());
  assert.deepEqual(topLevel, [
    'UEMLogChannel := class(log_channel){}',
    'EntitlementIcons<public> := module {}',
    'Phase4PublicApiInfo<public> := module:',
    'Phase4PublicApiEntitlements<public> := module:',
    'Phase4PublicApiPrices<public> := module:',
    'Phase4PublicApiOffers<public> := module:',
    'phase4_public_api_device_event_subscription<public> := class:',
    'phase4_public_api_device_inventory_listener := class:',
    'phase4_public_api_device := class(creative_device):',
  ]);
  assert.doesNotMatch(source, /\bUEM\.(?:Entitlements|Offers|Prices)\b/);
  assert.match(source, /AwaitAccessPassGrantedEvent<public>\(\)<suspends>:tuple\(player, int\)/);
});

test('UEFN editables are present while device plumbing remains private', () => {
  const source = generateVerseCode(publicApiItems, publicApiBundles, publicApiConfig, publicApiDisplayGroups);
  for (const editable of ['AccessPass_PurchaseTriggers : []trigger_device', 'AccessPass_PurchaseButtons : []button_device', 'AccessPass_SuccessTriggers : []trigger_device', 'SeasonPass_PurchaseButtons : []button_device', 'SeasonPass_SuccessTriggers : []trigger_device', 'CoinPack_PurchaseTriggers : []trigger_device', 'CoinPack_SuccessTriggers : []trigger_device', 'MysteryItem_PurchaseButtons : []button_device', 'MysteryItem_SuccessTriggers : []trigger_device', 'AllOffersStore_OpenButtons : []button_device', 'CoinStore_OpenTriggers : []trigger_device']) assert.ok(source.includes(`    ${editable}`), `missing editable ${editable}`);
  assert.match(source, /@editable:\n        ToolTip := UEM_AccessPass_purchaseTriggersToolTip\n        Categories := array\{UEM_EntitlementsCategory, UEM_AccessPass_Category, UEM_PurchaseTriggersCategory\}\n    AccessPass_PurchaseTriggers : \[\]trigger_device/);
  assert.match(source, /Activating an assigned Trigger device opens Epic's purchase interface for Access Pass/);
  assert.match(source, /Categories := array\{UEM_EntitlementsCategory, UEM_AccessPass_Category, UEM_SuccessTriggersCategory\}[\s\S]+AccessPass_SuccessTriggers : \[\]trigger_device/);
  assert.doesNotMatch(source, /PurchaseZones|mutator_zone_device|ZoneEntered|automatic zone prompt/i);
  assert.doesNotMatch(source, /AccessPassTriggers|AccessPassButtons|AccessPassZones|CoinStoreTriggers|Phase4StorefrontButtons/);
  for (const internal of ['OnAccessPassTriggerActivated', 'OnAccessPassButtonInteracted', 'ProcessAccessPassGrant', 'ProcessAccessPassRemoval', 'TryAcquireMarketplaceUI', 'ReleaseMarketplaceUI', 'ExecutePurchase', 'ExecuteStorefront', 'ShowAllOffers', 'ShowCoinStoreOffers', 'ReconcilePlayerEntitlements', 'LogDebug', 'LogWarning', 'LogError', 'EnableDebugLogging', 'UEMLogger']) {
    const line = source.split(/\r?\n/).find(candidate => candidate.includes(`${internal}(`) || candidate.includes(`${internal}:`));
    assert.ok(line, `missing generated internal helper ${internal}`);
    assert.equal(line!.includes('<public>'), false, `${internal} unexpectedly became public`);
  }
});

test('canonical helper signatures and event ownership are stable', () => {
  const source = generateVerseCode(publicApiItems, publicApiBundles, publicApiConfig, publicApiDisplayGroups);
  assert.match(source, /GrantAccessPass<public>\(Player:player, Quantity:int\)<suspends>:logic/);
  assert.match(source, /ConsumeCoinPack<public>\(Player:player, Quantity:int\)<suspends>:logic/);
  assert.match(source, /OpenDynamicBundlePurchase<public>\(Player:player\):void/);
  assert.match(source, /OpenAllOffersStore<public>\(Player:player\):void/);
  assert.match(source, /OpenCoinStore<public>\(Player:player\):void/);
  assert.doesNotMatch(source, /PromptBuy|ShowStorefront|OpenStorefront|OwnershipVerifiedEvent|QuantityDecreasedEvent|PurchaseEvent/);
});

test('custom notification signals remain private and use native Await semantics', () => {
  const source = generateVerseCode(publicApiItems, publicApiBundles, publicApiConfig, publicApiDisplayGroups);
  assert.match(source, /using \{ \/UnrealEngine\.com\/Marketplace \}/);
  assert.doesNotMatch(source, /using \{ \/Fortnite\.com\/Marketplace \}/);
  for (const stem of ['AccessPass', 'SeasonPass', 'CoinPack', 'MysteryItem']) {
    assert.match(source, new RegExp(`${stem}_GrantedSignal:event\\(tuple\\(player, int\\)\\)`));
    assert.match(source, new RegExp(`Await${stem}GrantedEvent<public>\\(\\)<suspends>:tuple\\(player, int\\) = ${stem}_GrantedSignal\\.Await\\(\\)`));
    assert.match(source, new RegExp(`${stem}_RemovedSignal:event\\(tuple\\(player, int\\)\\)`));
    assert.match(source, new RegExp(`${stem}_ReconciledSignal:event\\(tuple\\(player, int\\)\\)`));
  }
  for (const stem of ['CoinPack', 'MysteryItem']) {
    assert.match(source, new RegExp(`${stem}_ConsumedSignal:event\\(tuple\\(player, int\\)\\)`));
    assert.match(source, new RegExp(`Await${stem}ConsumedEvent<public>\\(\\)<suspends>:tuple\\(player, int\\) = ${stem}_ConsumedSignal\\.Await\\(\\)`));
  }
  assert.match(source, /AccessPass_GrantedSignal\.Signal\(\(Player, Quantity\)\)/);
  assert.match(source, /EmitAccessPassGranted\(Player:player, Quantity:int\):void =/);
  assert.match(source, /AccessPass_RemovedSignal\.Signal\(\(Player, Quantity\)\)/);
  assert.match(source, /AccessPass_ReconciledSignal\.Signal\(\(Player, AccessPassOwnedCount\)\)/);
  assert.doesNotMatch(source, /GrantedEvent\.Signal|RemovedEvent\.Signal|ReconciledEvent\.Signal|ConsumedEvent\.Signal/);
  assert.doesNotMatch(source, /Subscribe to the generated entitlement delta events from your own Verse/);
});

test('Grant returns the native result while Consume waits for an authoritative decrease', () => {
  const source = generateVerseCode(publicApiItems, publicApiBundles, publicApiConfig, publicApiDisplayGroups);
  for (const stem of ['AccessPass', 'SeasonPass', 'CoinPack', 'MysteryItem']) assert.match(source, new RegExp(`Grant${stem}<public>\\(Player:player, Quantity:int\\)<suspends>:logic`));
  for (const stem of ['CoinPack', 'MysteryItem']) assert.match(source, new RegExp(`Consume${stem}<public>\\(Player:player, Quantity:int\\)<suspends>:logic`));
  assert.doesNotMatch(source, /ConsumeAccessPass<public>|ConsumeSeasonPass<public>/);
  assert.match(source, /GrantAccessPass called with a non-positive quantity/);
  assert.match(source, /ConsumeCoinPack called with a non-positive quantity/);
  assert.match(source, /ProcessMysteryItemGrant\(Player:player, Quantity:int\):void =\n[\s\S]+spawn\{AutoConsumeMysteryItem\(Player, Quantity\)\}/);
  assert.match(source, /AutoConsumeMysteryItem\(Player:player, Quantity:int\)<suspends>:void =\n        Visit := CurrentVisit\(Player\)\n        Sleep\(0\.0\)[\s\S]*?Result := ConsumeMysteryItem\(Player, Quantity\)/);
  for (const declaration of ['GrantAccessPass', 'GrantMysteryItem']) {
    const start = source.indexOf(`    ${declaration}<public>`);
    assert.notEqual(start, -1, `missing ${declaration}`);
    const nextDeclaration = source.slice(start + 1).search(/\n    [A-Za-z_][A-Za-z0-9_]*(?:<|\()/);
    const body = source.slice(start, nextDeclaration < 0 ? undefined : start + 1 + nextDeclaration);
    assert.doesNotMatch(body, /\.Signal\(/, `${declaration} must not signal entitlement events directly`);
  }
  for (const declaration of ['ConsumeCoinPack', 'ConsumeMysteryItem']) {
    const start = source.indexOf(`    ${declaration}<public>`);
    assert.notEqual(start, -1, `missing ${declaration}`);
    const nextDeclaration = source.slice(start + 1).search(/\n    [A-Za-z_][A-Za-z0-9_]*(?:<|\()/);
    const body = source.slice(start, nextDeclaration < 0 ? undefined : start + 1 + nextDeclaration);
    assert.match(body, /RequestId := Queue/);
    assert.match(body, /if \(not Result\?\):[\s\S]+Remove[\s\S]+no Consumed event will be emitted/);
    assert.match(body, /else:\n                (?:LogDebug\([^\n]+\)\n                )?Confirm/);
    assert.doesNotMatch(body, /_ConsumedSignal\.Signal/);
  }
  assert.match(source, /RecordCoinPackConsumeDelta\(Player, 0 - EntitlementChange\.Change, Cutoff\)/);
  assert.match(source, /RecordMysteryItemConsumeDelta\(Player, 0 - EntitlementChange\.Change, Cutoff\)/);
  assert.match(source, /ConfirmCoinPackConsumeIntent\(Player:player, RequestId:int\):void/);
  assert.match(source, /ConfirmMysteryItemConsumeIntent\(Player:player, RequestId:int\):void/);
  assert.match(source, /var CoinPack_PendingConsumeIntents:\[player\]\[\]tuple\(int, int, logic, int\) = map\{\}/);
  assert.match(source, /var MysteryItem_PendingConsumeIntents:\[player\]\[\]tuple\(int, int, logic, int\) = map\{\}/);
  assert.match(source, /Consumed is correlated to a pending generated consume intent and emitted only after native success and a matching authoritative negative entitlement delta/);
  assert.doesNotMatch(source, /EntitlementChange\.Change < 0[\s\S]+ConsumedSignal\.Signal\(\(Player, 0 - EntitlementChange\.Change\)\)/);
});

test('canonical ownership query helpers are public, suspending, and entitlement-scoped', () => {
  const source = generateVerseCode(publicApiItems, publicApiBundles, publicApiConfig, publicApiDisplayGroups);
  for (const stem of ['AccessPass', 'SeasonPass', 'CoinPack', 'MysteryItem']) {
    assert.match(source, new RegExp(`Get${stem}Count<public>\\(Player:player\\)<suspends>:int`));
    assert.match(source, new RegExp(`Has${stem}<public>\\(Player:player\\)<suspends>:logic`));
  }
  assert.doesNotMatch(source, /GetMysteryItemMobileCount<public>|HasMysteryItemMobile<public>/);
  assert.doesNotMatch(source, /GetStarterBundleCount<public>|HasStarterBundle<public>/);
  assert.doesNotMatch(source, /GetCoinStoreCount<public>|HasCoinStore<public>/);
});
