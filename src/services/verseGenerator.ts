import { AlternateOffer, BundleOffer, BundleOfferItem, EntitlementItem, OfferDisplayEntry, OfferDisplayGroup, OfferRestrictions, ProjectConfig, StorefrontMembership } from '../types/entitlement';
import { cleanManagedData, normalizeBundle, normalizeEntitlement, normalizeOfferDisplayGroup, normalizeStorefrontMembership } from './projectSchema';
import { MANIFEST_BEGIN, MANIFEST_END } from './verseParser';
import { toVerseApiStem } from './verseIdentity';
import { derivePublicIdentity } from './publicIdentity';
import { generatedOfferDescription, isValidMarketplacePrice, MARKETPLACE_CONSTRAINTS } from '../constants/marketplaceValidation';
import { legacyStorefrontMembership, resolveStorefrontEntry } from './storefrontMembership';
import { bundleQuantityBehavior, dynamicPriceEnabled, getBundleBehavior, isDynamicBundle, runtimeBundleLimits } from './dynamicOffers';
import { GeneratedSymbolRegistry } from './generatedSymbols';
import {
  EDITABLE_CATEGORY_LABELS,
  EDITABLE_METADATA_SYMBOLS,
  editableMetadataSymbol,
  entitlementEditableNames,
  storefrontEditableName,
} from './editableBindings';

const DEBUG_EDITABLE_KEY = 'EnableDebugLogging';

const UEM_LOG_CHANNEL = 'UEMLogChannel';

function escapeVerseString(value: string): string {
  return value
    .replace(/\\/g, '\\\\')
    .replace(/"/g, '\\"')
    // Verse treats {Expr} in a string literal as interpolation; creator text must stay literal.
    .replace(/\{/g, '\\{')
    .replace(/\}/g, '\\}')
    .replace(/\r/g, '')
    .replace(/\n/g, '\\n')
    .replace(/\t/g, '\\t')
    .replace(/[\u0000-\u001f\u007f]/g, character => `\\u${character.charCodeAt(0).toString(16).padStart(4, '0')}`);
}

function encodeBase64Utf8(value: string): string {
  const bytes = new TextEncoder().encode(value);
  let binary = '';
  for (let offset = 0; offset < bytes.length; offset += 8192) binary += String.fromCharCode(...bytes.subarray(offset, offset + 8192));
  return btoa(binary);
}

function canonicalizeManifestValue(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(canonicalizeManifestValue);
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.entries(value as Record<string, unknown>).sort(([left], [right]) => left.localeCompare(right)).map(([key, entry]) => [key, canonicalizeManifestValue(entry)]));
  }
  return value;
}

function manifestLines(
  entitlements: EntitlementItem[],
  bundles: BundleOffer[],
  storefrontMembership: StorefrontMembership,
  retiredVerseKeys: string[],
  config: ProjectConfig,
): string {
  const encoded = encodeBase64Utf8(JSON.stringify(canonicalizeManifestValue(cleanManagedData(entitlements, bundles, storefrontMembership, retiredVerseKeys, config))));
  const chunks = encoded.match(/.{1,100}/g) ?? [];
  return `${MANIFEST_BEGIN}\n${chunks.map(chunk => `# UEM_DATA ${chunk}`).join('\n')}\n${MANIFEST_END}\n\n`;
}

function displayedDescription(description: string, durationDescription = '', odds = ''): string {
  return generatedOfferDescription(description, durationDescription, odds);
}

type EditableDescriptor = {
  key: string;
  displayName: string;
  propertyName: string;
  type: string;
  role: 'purchaseTriggers' | 'purchaseButtons' | 'successTriggers' | 'ownershipConfirmedTriggers' | 'openTriggers' | 'openButtons';
  tooltip: string;
  rootCategory: 'entitlements' | 'storefronts';
};

function editableCategorySymbol(key: string): string {
  return editableMetadataSymbol(key, 'Category');
}

function editableDescriptors(
  entitlements: EntitlementItem[],
  config: ProjectConfig,
  offerDisplayGroups: OfferDisplayGroup[],
): EditableDescriptor[] {
  const descriptors: EditableDescriptor[] = [];
  for (const item of entitlements) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    const descriptorKey = identity.apiStem;
    const names = entitlementEditableNames(item.verseKey, identity.apiStem);
    if (item.triggers.generateTriggerBinding) descriptors.push({
      key: descriptorKey,
      displayName: item.name || item.verseKey,
      propertyName: names.purchaseTriggers,
      type: '[]trigger_device',
      role: 'purchaseTriggers',
      tooltip: `Activating an assigned Trigger device opens Epic's purchase interface for ${item.name || item.verseKey}. Use it only with a deliberate player purchase interaction.`,
      rootCategory: 'entitlements',
    });
    if (item.triggers.generateButtonBinding) descriptors.push({
      key: descriptorKey,
      displayName: item.name || item.verseKey,
      propertyName: names.purchaseButtons,
      type: '[]button_device',
      role: 'purchaseButtons',
      tooltip: `Interacting with an assigned Button device opens Epic's purchase interface for ${item.name || item.verseKey}.`,
      rootCategory: 'entitlements',
    });
    if (item.triggers.generateSuccessTriggerBinding) descriptors.push({
      key: descriptorKey,
      displayName: item.name || item.verseKey,
      propertyName: names.successTriggers,
      type: '[]trigger_device',
      role: 'successTriggers',
      tooltip: `Activating an assigned Trigger device fires once after an authoritative successful ${item.itemType === 'consumable' && item.autoConsume ? 'Consumed' : 'Granted'} event for ${item.name || item.verseKey}. The event quantity is available through the awaitable Verse API.`,
      rootCategory: 'entitlements',
    });
    if (item.itemType === 'durable' && item.triggers.generateOwnershipConfirmedTriggerBinding) descriptors.push({
      key: descriptorKey,
      displayName: item.name || item.verseKey,
      propertyName: names.ownershipConfirmedTriggers,
      type: '[]trigger_device',
      role: 'ownershipConfirmedTriggers',
      tooltip: `Activating an assigned Trigger device fires once when reconciliation confirms that ${item.name || item.verseKey} is owned on player join. It is intended for durable access effects and does not represent a new purchase.`,
      rootCategory: 'entitlements',
    });
  }
  if (config.generateStorefrontBinding) descriptors.push({
    key: 'AllOffersStore',
    displayName: 'All Offers',
    propertyName: storefrontEditableName('AllOffersStore', 'openButtons'),
    type: '[]button_device',
    role: 'openButtons',
    tooltip: 'Interacting with an assigned Button device opens the all-offers storefront.',
    rootCategory: 'storefronts',
  });
  for (const group of offerDisplayGroups) {
    const identity = derivePublicIdentity(group, config, 'storefront');
    if (group.generateTriggerBinding) descriptors.push({
      key: identity.apiStem,
      displayName: group.name || group.verseKey,
      propertyName: storefrontEditableName(group.verseKey, 'openTriggers', identity.apiStem),
      type: '[]trigger_device',
      role: 'openTriggers',
      tooltip: `Activating an assigned Trigger device opens the ${group.name || group.verseKey} storefront. Use it with a deliberate player interaction.`,
      rootCategory: 'storefronts',
    });
  }
  return descriptors;
}

function editableMetadataLines(descriptors: EditableDescriptor[]): string[] {
  const messages = new Map<string, string>();
  const add = (symbol: string, value: string) => { if (!messages.has(symbol)) messages.set(symbol, value); };
  add(EDITABLE_METADATA_SYMBOLS.debugCategory, EDITABLE_CATEGORY_LABELS.debug);
  add(editableMetadataSymbol(DEBUG_EDITABLE_KEY, 'ToolTip'), 'Enable additional Transaction Manager runtime diagnostics in the Verse log.');
  const roleSymbols: Record<EditableDescriptor['role'], string> = {
    purchaseTriggers: EDITABLE_METADATA_SYMBOLS.purchaseTriggersCategory,
    purchaseButtons: EDITABLE_METADATA_SYMBOLS.purchaseButtonsCategory,
    successTriggers: EDITABLE_METADATA_SYMBOLS.successTriggersCategory,
    ownershipConfirmedTriggers: EDITABLE_METADATA_SYMBOLS.ownershipConfirmedTriggersCategory,
    openTriggers: EDITABLE_METADATA_SYMBOLS.openTriggersCategory,
    openButtons: EDITABLE_METADATA_SYMBOLS.openButtonsCategory,
  };
  const roleLabels: Record<EditableDescriptor['role'], string> = {
    purchaseTriggers: EDITABLE_CATEGORY_LABELS.purchaseTriggers,
    purchaseButtons: EDITABLE_CATEGORY_LABELS.purchaseButtons,
    successTriggers: EDITABLE_CATEGORY_LABELS.successTriggers,
    ownershipConfirmedTriggers: EDITABLE_CATEGORY_LABELS.ownershipConfirmedTriggers,
    openTriggers: EDITABLE_CATEGORY_LABELS.openTriggers,
    openButtons: EDITABLE_CATEGORY_LABELS.openButtons,
  };
  const rootSymbols = {
    entitlements: EDITABLE_METADATA_SYMBOLS.entitlementsCategory,
    storefronts: EDITABLE_METADATA_SYMBOLS.storefrontsCategory,
  } as const;
  const rootLabels = {
    entitlements: EDITABLE_CATEGORY_LABELS.entitlements,
    storefronts: EDITABLE_CATEGORY_LABELS.storefronts,
  } as const;
  for (const descriptor of descriptors) {
    add(rootSymbols[descriptor.rootCategory], rootLabels[descriptor.rootCategory]);
    add(editableCategorySymbol(descriptor.key), descriptor.displayName);
    add(roleSymbols[descriptor.role], roleLabels[descriptor.role]);
    add(editableMetadataSymbol(descriptor.key, `${descriptor.role}ToolTip`), descriptor.tooltip);
  }
  return [
    '# Generated editable metadata for the UEFN Details panel.',
    ...Array.from(messages.entries(), ([symbol, value]) => `${symbol}<localizes>:message = "${escapeVerseString(value)}"`),
    '',
  ];
}

function editableAttributeLines(descriptor: EditableDescriptor): string[] {
  const roleCategories: Record<EditableDescriptor['role'], string> = {
    purchaseTriggers: EDITABLE_METADATA_SYMBOLS.purchaseTriggersCategory,
    purchaseButtons: EDITABLE_METADATA_SYMBOLS.purchaseButtonsCategory,
    successTriggers: EDITABLE_METADATA_SYMBOLS.successTriggersCategory,
    ownershipConfirmedTriggers: EDITABLE_METADATA_SYMBOLS.ownershipConfirmedTriggersCategory,
    openTriggers: EDITABLE_METADATA_SYMBOLS.openTriggersCategory,
    openButtons: EDITABLE_METADATA_SYMBOLS.openButtonsCategory,
  };
  return [
    '    @editable:',
    `        ToolTip := ${editableMetadataSymbol(descriptor.key, `${descriptor.role}ToolTip`)}`,
    `        Categories := array{${descriptor.rootCategory === 'entitlements' ? EDITABLE_METADATA_SYMBOLS.entitlementsCategory : EDITABLE_METADATA_SYMBOLS.storefrontsCategory}, ${editableCategorySymbol(descriptor.key)}, ${roleCategories[descriptor.role]}}`,
    `    ${descriptor.propertyName} : ${descriptor.type} = array{}`,
  ];
}

function metadataModule(metadataStem: string, name: string, description: string, shortDescription: string, durationDescription = '', odds = ''): string {
  return [
    `    ${metadataStem}<public> := module:`,
    `        Name<public><localizes>:message = "${escapeVerseString(name)}"`,
    `        Description<public><localizes>:message = "${escapeVerseString(displayedDescription(description, durationDescription, odds))}"`,
    `        ShortDescription<public><localizes>:message = "${escapeVerseString(shortDescription)}"`,
    '',
  ].join('\n');
}

function debugEditableLines(): string[] {
  return [
    '    # Runtime Diagnostics',
    '    @editable:',
    `        ToolTip := ${editableMetadataSymbol(DEBUG_EDITABLE_KEY, 'ToolTip')}`,
    `        Categories := array{${EDITABLE_METADATA_SYMBOLS.debugCategory}}`,
    `    ${DEBUG_EDITABLE_KEY}:logic = false`,
  ];
}

function restrictionLines(restrictions: OfferRestrictions | undefined): string {
  const blockedCountryCodes = [...new Set(restrictions?.blockedCountryCodes ?? [])];
  const blockedPlatformFamilies = [...new Set(restrictions?.blockedPlatformFamilies ?? [])];
  const hasConfiguredRestrictions = Boolean(
    restrictions && (
      restrictions.minimumPurchaseAge !== undefined
      || blockedCountryCodes.length > 0
      || blockedPlatformFamilies.length > 0
    ),
  );
  if (!hasConfiguredRestrictions) return '';

  const lines: string[] = [];
  for (const country of blockedCountryCodes) lines.push(`            CountryCode <> "${escapeVerseString(country)}"`);
  for (const platform of blockedPlatformFamilies) lines.push(`            PlatformFamily <> "${escapeVerseString(platform)}"`);
  lines.push(`            return ${restrictions?.minimumPurchaseAge ?? 0}`);
  return [
    '        GetMinPurchaseAge<override>(CountryCode:string, SubdivisionCode:string, PlatformFamily:string)<decides><computes>:int =',
    ...lines,
    '',
  ].join('\n');
}

function oddsForItem(item: EntitlementItem): string {
  return item.flags.paidRandomItem ? item.flags.paidRandomItemOdds.trim() : '';
}

function offerClass(
  offerStem: string,
  metadataKey: string,
  entitlementStem: string,
  priceModule: string,
  priceStem: string,
  iconTexture: string,
  restrictions: OfferRestrictions | undefined,
): string {
  const restriction = restrictionLines(restrictions);
  return [
    `    ${offerStem}_offer<public> := class(entitlement_offer):`,
    `        var Name<override>:message = ${metadataKey}.Name`,
    `        var Description<override>:message = ${metadataKey}.Description`,
    `        var ShortDescription<override>:message = ${metadataKey}.ShortDescription`,
    `        var Icon<override>:texture = ${iconTexture}`,
    `        EntitlementType<override>:concrete_subtype(entitlement) = ${entitlementStem}_entitlement`,
    `        Price<override>:price_dimension = MakePriceVBucks(${priceModule}.${priceStem}_price)`,
    restriction,
    '',
  ].filter(Boolean).join('\n');
}

function dynamicOfferClass(
  offerStem: string,
  metadataKey: string,
  entitlementStem: string,
  priceModule: string,
  priceStem: string,
  iconTexture: string,
  restrictions: OfferRestrictions | undefined,
): string {
  return [
    `    ${offerStem}_dynamic_offer<public> := class(entitlement_offer):`,
    `        var Name<override>:message = ${metadataKey}.Name`,
    `        var Description<override>:message = ${metadataKey}.Description`,
    `        var ShortDescription<override>:message = ${metadataKey}.ShortDescription`,
    `        var Icon<override>:texture = ${iconTexture}`,
    `        EntitlementType<override>:concrete_subtype(entitlement) = ${entitlementStem}_entitlement`,
    // Verse does not allow an instance member to be read from another member
    // initializer. The runtime factory supplies the overridden Price field
    // when it constructs this offer class.
    `        Price<override>:price_dimension = MakePriceVBucks(${priceModule}.${priceStem}_price)`,
    restrictionLines(restrictions),
    '',
  ].filter(Boolean).join('\n');
}

function runtimePriceChoices(): string {
  const choices = Array.from(
    { length: (MARKETPLACE_CONSTRAINTS.priceMaxVBucks - MARKETPLACE_CONSTRAINTS.priceMinVBucks) / MARKETPLACE_CONSTRAINTS.priceStepVBucks + 1 },
    (_, index) => `${MARKETPLACE_CONSTRAINTS.priceMinVBucks + index * MARKETPLACE_CONSTRAINTS.priceStepVBucks}.0`,
  ).map(value => `PriceVBucks = ${value}`);

  // Verse parses a long left-associative `or` chain as a deeply nested
  // expression. Keep the exact marketplace allow-list, but balance the tree
  // so runtime-priced catalogs remain below Verse's expression-depth limit.
  const balancedOr = (values: string[]): string => {
    if (values.length === 1) return values[0];
    const midpoint = Math.ceil(values.length / 2);
    return `(${balancedOr(values.slice(0, midpoint))} or ${balancedOr(values.slice(midpoint))})`;
  };

  return balancedOr(choices);
}

function sharedRuntimePriceValidationLines(): string[] {
  return [
    '    IsValidRuntimePrice<public>(PriceVBucks:float)<transacts>:logic =',
    `        if (${runtimePriceChoices()}):`,
    '            return true',
    '        false',
    '',
  ];
}

function directRuntimeOfferLines(
  itemKey: string,
  offersModule: string,
  apiStem = toVerseApiStem(itemKey),
  offerStem = itemKey,
): string[] {
  const pascal = apiStem;
  const optionType = `${pascal}RuntimeOptions`;
  return [
    `    ${optionType}<public> := struct:`,
    '        PriceVBucks:float',
    '',
    `    Make${pascal}DynamicOffer<public>(Options:${optionType})<transacts>:?offer =`,
    '        if (IsValidRuntimePrice(Options.PriceVBucks) = false):',
    '            return false',
    `        option{${offersModule}.${offerStem}_dynamic_offer{Price := MakePriceVBucks(Options.PriceVBucks)}}`,
    '',
  ];
}

type GeneratedBundleOffer = {
  key: string;
  metadataKey: string;
  iconTexture: string;
  priceReference: string;
  restrictions?: OfferRestrictions;
};

function generatedBundleOffer(
  bundle: BundleOffer,
  config: ProjectConfig,
): GeneratedBundleOffer {
  const identity = derivePublicIdentity(bundle, config, 'bundle');
  return {
    key: identity.offerStem ?? bundle.verseKey,
    metadataKey: identity.paths.metadata!,
    iconTexture: bundle.iconTexture,
    priceReference: identity.paths.price!,
    restrictions: bundle.restrictions,
  };
}

function bundleOfferClass(
  source: GeneratedBundleOffer,
  contents: string,
  suffix = '',
): string {
  const classKey = `${source.key}${suffix}`;
  return [
    `    ${classKey}_offer<public> := class(bundle_offer):`,
    `        var Name<override>:message = ${source.metadataKey}.Name`,
    `        var Description<override>:message = ${source.metadataKey}.Description`,
    `        var ShortDescription<override>:message = ${source.metadataKey}.ShortDescription`,
    `        var Icon<override>:texture = ${source.iconTexture}`,
    `        Offers<override>:[]tuple(offer, int) = ${contents}`,
    `        Price<override>:price_dimension = MakePriceVBucks(${source.priceReference})`,
    restrictionLines(source.restrictions),
    '',
  ].filter(Boolean).join('\n');
}

function dynamicBundleOfferClass(source: GeneratedBundleOffer): string {
  const classKey = `${source.key}_dynamic`;
  return [
    `    ${classKey}_offer<public> := class(bundle_offer):`,
    `        var Name<override>:message = ${source.metadataKey}.Name`,
    `        var Description<override>:message = ${source.metadataKey}.Description`,
    `        var ShortDescription<override>:message = ${source.metadataKey}.ShortDescription`,
    `        var Icon<override>:texture = ${source.iconTexture}`,
    `        Offers<override>:[]tuple(offer, int) = array{}`,
    `        Price<override>:price_dimension = MakePriceVBucks(${source.priceReference})`,
    restrictionLines(source.restrictions),
    '',
  ].filter(Boolean).join('\n');
}

function dynamicRemainingEntry(bundle: BundleOffer): BundleOfferItem | undefined {
  const behavior = getBundleBehavior(bundle);
  return behavior.mode === 'fill-to-max' ? behavior.fillToMaxEntry : undefined;
}

function runtimeBundleEntries(bundle: BundleOffer): BundleOfferItem[] {
  return bundle.items.filter(entry => bundleQuantityBehavior(bundle, entry) === 'runtime');
}

function hasRuntimeBundleValues(bundle: BundleOffer): boolean {
  const behavior = getBundleBehavior(bundle);
  return behavior.mode === 'runtime';
}

function assertGeneratedSymbolSafety(entitlements: EntitlementItem[], bundles: BundleOffer[], storefrontMembership: StorefrontMembership, config: ProjectConfig): void {
  const registry = new GeneratedSymbolRegistry();
  const register = (name: string, owner: string) => {
    const conflict = registry.register(name, owner);
    if (conflict) throw new Error('Cannot generate Verse: generated symbol "' + conflict.name + '" conflicts between ' + conflict.previousOwner + ' and ' + conflict.owner + '. Fix it in Validation.');
  };
  for (const [field, value] of [
    ['assetFolderName', config.assetFolderName],
    ['deviceClassName', config.deviceClassName],
    ['infoModuleName', config.infoModuleName],
    ['entitlementsModuleName', config.entitlementsModuleName],
    ['pricesModuleName', config.pricesModuleName],
    ['offersModuleName', config.offersModuleName],
  ] as Array<[string, string]>) register(value, 'config.' + field);
  register(`${config.deviceClassName}_event_subscription`, 'generated callback subscription');
  register(`${config.deviceClassName}_inventory_listener`, 'generated inventory listener');
  const registerIdentity = (record: EntitlementItem | BundleOffer, kind: 'entitlement' | 'bundle', owner: string, parent?: EntitlementItem) => {
    const identity = derivePublicIdentity(record, config, kind, parent);
    for (const name of [identity.apiStem, identity.metadataStem, identity.entitlementStem, identity.priceStem, identity.offerStem]) {
      if (name) register(name, owner);
    }
  };
  for (const item of entitlements) {
    registerIdentity(item, 'entitlement', 'entitlement.' + item.id);
    for (const alternate of item.alternateOffers ?? []) {
      const identity = derivePublicIdentity(alternate, config, 'alternate_offer', item);
      for (const name of [identity.apiStem, identity.metadataStem, identity.priceStem, identity.offerStem]) {
        if (name) register(name, 'alternate.' + alternate.id);
      }
    }
  }
  for (const bundle of bundles) registerIdentity(bundle, 'bundle', 'bundle.' + bundle.id);
  for (const storefront of storefrontMembership.focused) {
    const identity = derivePublicIdentity(storefront, config, 'storefront');
    register(identity.apiStem, 'storefront.' + storefront.id);
  }
}

function assertRenderableConfiguration(entitlements: EntitlementItem[], bundles: BundleOffer[], storefrontMembership: StorefrontMembership, config: ProjectConfig): void {
  assertGeneratedSymbolSafety(entitlements, bundles, storefrontMembership, config);
  for (const item of entitlements) {
    if (item.itemType !== 'durable' && item.itemType !== 'consumable') {
      throw new Error(`Cannot generate Verse: ${item.name || item.verseKey} has an unsupported entitlement type. Fix it in Validation.`);
    }
    if (!isValidMarketplacePrice(item.priceVBucks)) {
      throw new Error(`Cannot generate Verse: ${item.name || item.verseKey} has an invalid V-Bucks price. Fix it in Validation.`);
    }
    if (item.itemType === 'durable' && (item.maxCount !== 1 || item.autoConsume)) {
      throw new Error(`Cannot generate Verse: ${item.name || item.verseKey} has an invalid durable MaxCount or auto-consume setting. Fix it in Validation.`);
    }
    if (item.itemType === 'consumable' && (!Number.isSafeInteger(item.maxCount) || item.maxCount < MARKETPLACE_CONSTRAINTS.maxCountMin || item.maxCount > MARKETPLACE_CONSTRAINTS.maxCount)) {
      throw new Error(`Cannot generate Verse: ${item.name || item.verseKey} has an invalid consumable MaxCount. Fix it in Validation.`);
    }
  }
  const entitlementById = new Set(entitlements.map(item => item.id));
  const bundleById = new Map(bundles.map(bundle => [bundle.id, bundle]));
  if (entitlementById.size !== entitlements.length || bundleById.size !== bundles.length) {
    throw new Error('Cannot generate Verse: project records contain duplicate stable identifiers. Fix the duplicate records in Validation.');
  }
  for (const bundle of bundles) {
    if (isDynamicBundle(bundle) && !dynamicRemainingEntry(bundle) && !hasRuntimeBundleValues(bundle)) continue;
    for (const [index, entry] of bundle.items.entries()) {
      const hasEntitlement = Boolean(entry.entitlementId && entitlementById.has(entry.entitlementId));
      const nestedBundle = entry.bundleId ? bundleById.get(entry.bundleId) : undefined;
      if (hasEntitlement === Boolean(nestedBundle) || (!hasEntitlement && !nestedBundle)) {
        throw new Error(`Cannot generate Verse: ${bundle.name || bundle.verseKey} has an unresolved bundle reference at entry ${index + 1}. Fix the bundle contents in Validation.`);
      }
      if (nestedBundle && isDynamicBundle(nestedBundle) && !dynamicRemainingEntry(nestedBundle) && !hasRuntimeBundleValues(nestedBundle)) {
        throw new Error(`Cannot generate Verse: ${bundle.name || bundle.verseKey} references the invalid dynamic bundle ${nestedBundle.name || nestedBundle.verseKey}. Fix the dynamic bundle in Validation.`);
      }
      if (entry.offerVerseKey && hasEntitlement) {
        const item = entitlements.find(candidate => candidate.id === entry.entitlementId);
        const reference = entry.offerVerseKey.toLowerCase();
        const validVariant = item?.verseKey.toLowerCase() === reference
          || item?.alternateOffers?.some(offer => offer.verseKey.toLowerCase() === reference || offer.id.toLowerCase() === reference);
        if (!validVariant) throw new Error(`Cannot generate Verse: ${bundle.name || bundle.verseKey} references a missing offer variant at entry ${index + 1}. Fix the bundle contents in Validation.`);
      }
    }
  }

  const visiting = new Set<string>();
  const visited = new Set<string>();
  const visit = (bundle: BundleOffer): void => {
    if (visiting.has(bundle.id)) throw new Error(`Cannot generate Verse: nested bundle cycle includes ${bundle.name || bundle.verseKey}. Fix the bundle cycle in Validation.`);
    if (visited.has(bundle.id)) return;
    visiting.add(bundle.id);
    for (const entry of bundle.items) {
      const nested = entry.bundleId ? bundleById.get(entry.bundleId) : undefined;
      if (nested) visit(nested);
    }
    visiting.delete(bundle.id);
    visited.add(bundle.id);
  };
  bundles.forEach(visit);
}

function resolveBundleEntry(entry: BundleOfferItem, entitlements: EntitlementItem[], bundles: BundleOffer[], config: ProjectConfig): string {
  if (entry.bundleId) {
    const nested = bundles.find(bundle => bundle.id === entry.bundleId);
    const identity = nested ? derivePublicIdentity(nested, config, 'bundle') : undefined;
    return `${identity?.offerStem ?? 'invalid'}_offer{}`;
  }
  const item = entitlements.find(candidate => candidate.id === entry.entitlementId);
  const reference = entry.offerVerseKey?.toLowerCase();
  const alternate = reference ? item?.alternateOffers?.find(offer => offer.verseKey.toLowerCase() === reference || offer.id.toLowerCase() === reference) : undefined;
  const primary = item && (!reference || item.verseKey.toLowerCase() === reference) ? item : undefined;
  const offerIdentity = alternate
    ? derivePublicIdentity(alternate, config, 'alternate_offer', item)
    : primary
      ? derivePublicIdentity(primary, config, 'entitlement')
      : undefined;
  return `${offerIdentity?.offerStem ?? (entry.offerVerseKey || item?.verseKey || 'invalid')}_offer{}`;
}

function storefrontReferences(entries: OfferDisplayEntry[], entitlements: EntitlementItem[], bundles: BundleOffer[], offersModule: string, config: ProjectConfig): string[] {
  const references: string[] = [];
  for (const entry of entries) {
    const resolved = resolveStorefrontEntry(entry, entitlements, bundles);
    if (!resolved || (resolved.kind === 'bundle' && isDynamicBundle(resolved.bundle))) continue;
    const identity = resolved.kind === 'bundle'
      ? derivePublicIdentity(resolved.bundle, config, 'bundle')
      : resolved.kind === 'alternate'
        ? derivePublicIdentity(resolved.offer, config, 'alternate_offer', resolved.item)
        : derivePublicIdentity(resolved.item, config, 'entitlement');
    references.push(`${offersModule}.${identity.offerStem}_offer{}`);
  }
  return references;
}

function paidRandomDisclosuresForBundle(bundle: BundleOffer, entitlements: EntitlementItem[], bundles: BundleOffer[], visited = new Set<string>()): string[] {
  if (visited.has(bundle.id)) return [];
  const next = new Set(visited).add(bundle.id);
  const disclosures: string[] = [];
  for (const entry of bundle.items) {
    const item = entry.entitlementId ? entitlements.find(candidate => candidate.id === entry.entitlementId) : undefined;
    const odds = item?.flags.paidRandomItem ? item.flags.paidRandomItemOdds.trim() : '';
    if (item?.flags.paidRandomItem && odds) disclosures.push(`${item.name}: ${odds}`);
    const nested = entry.bundleId ? bundles.find(candidate => candidate.id === entry.bundleId) : undefined;
    if (nested) disclosures.push(...paidRandomDisclosuresForBundle(nested, entitlements, bundles, next));
  }
  return [...new Set(disclosures)];
}

/**
 * Direct Marketplace offers carry paid-random classification on their
 * entitlement metadata, and Epic applies the relevant Purchase API rules.
 * Transaction Manager does not generate creator-authored random redemption/use logic, so a
 * paid-random check belongs at that future redemption boundary, not here.
 */
export function generateVerseCode(
  entitlements: EntitlementItem[],
  bundles: BundleOffer[] = [],
  config: ProjectConfig,
  storefrontInput: StorefrontMembership | OfferDisplayGroup[] = [],
  retiredVerseKeys: string[] = [],
): string {
  // Keep direct generation and parse -> regenerate output identical even when
  // callers provide older or partially populated managed-data shapes.
  entitlements = entitlements.map(normalizeEntitlement);
  bundles = bundles.map(normalizeBundle);
  const storefrontMembership = Array.isArray(storefrontInput)
    ? legacyStorefrontMembership(entitlements, bundles, storefrontInput.map(normalizeOfferDisplayGroup))
    : normalizeStorefrontMembership(storefrontInput, entitlements, bundles).membership;
  assertRenderableConfiguration(entitlements, bundles, storefrontMembership, config);
  const offerDisplayGroups = storefrontMembership.focused;
  const infoModule = config.infoModuleName;
  const entModule = config.entitlementsModuleName;
  const priceModule = config.pricesModuleName;
  const offersModule = config.offersModuleName;
  const deviceClass = config.deviceClassName;
  const lines: string[] = [];
  const push = (...values: string[]) => lines.push(...values);

  push(
    `# ${config.targetVerseFileName}`,
    '# Generated and managed by ADEPT Interactive UEFN Transaction Manager. Do not edit manually.',
    '# Configure through Transaction Manager and integrate from your own Verse using the generated public API; regeneration may replace this file.',
    '',
    manifestLines(entitlements, bundles, storefrontMembership, retiredVerseKeys, config),
    'using { /Fortnite.com/Devices }',
    'using { /UnrealEngine.com/Marketplace }',
    'using { /Fortnite.com/Playspaces }',
    'using { /UnrealEngine.com/Temporary/Diagnostics }',
    'using { /Verse.org/Assets }',
    'using { /Verse.org/Concurrency }',
    'using { /Verse.org/Simulation }',
    '',
    `${UEM_LOG_CHANNEL} := class(log_channel){}`,
    '',
    `${config.assetFolderName}<public> := module {}`,
    '',
    `${infoModule}<public> := module:`,
  );

  for (const item of entitlements) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    push(metadataModule(identity.metadataStem!, item.name, item.description, item.shortDescription, item.durationDescription ?? '', oddsForItem(item)));
    for (const alternate of item.alternateOffers ?? []) {
      const alternateIdentity = derivePublicIdentity(alternate, config, 'alternate_offer', item);
      push(metadataModule(alternateIdentity.metadataStem!, alternate.name, alternate.description, alternate.shortDescription, alternate.durationDescription ?? '', oddsForItem(item)));
    }
  }
  for (const bundle of bundles) {
    const bundleOdds = paidRandomDisclosuresForBundle(bundle, entitlements, bundles).join('; ');
    const identity = derivePublicIdentity(bundle, config, 'bundle');
    push(metadataModule(identity.metadataStem!, bundle.name, bundle.description, bundle.shortDescription, bundle.durationDescription ?? '', bundleOdds));
  }

  push(`${entModule}<public> := module:`, `    using { ${infoModule} }`, '', '    basic_entitlement<public> := class<abstract><castable>(entitlement){}', '');
  for (const item of entitlements) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    const metadataKey = identity.metadataStem!;
    push(
      `    ${identity.entitlementStem}_entitlement<public> := class<concrete>(basic_entitlement):`,
      `        var Name<override>:message = ${metadataKey}.Name`,
      `        var Description<override>:message = ${metadataKey}.Description`,
      `        var ShortDescription<override>:message = ${metadataKey}.ShortDescription`,
      `        var Icon<override>:texture = ${item.iconTexture}`,
      `        PaidRandomItem<override>:logic = ${item.flags.paidRandomItem}`,
      `        PaidArea<override>:logic = ${item.flags.paidArea}`,
      `        Consumable<override>:logic = ${item.itemType === 'consumable'}`,
      `        MaxCount<override>:int = ${item.itemType === 'durable' ? 1 : item.maxCount}`,
      `        ConsequentialToGameplay<override>:logic = ${item.flags.consequentialToGameplay}`,
      '',
    );
  }

  push(`${priceModule}<public> := module:`);
  for (const item of entitlements) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    push(`    ${identity.priceStem}_price<public>:float = ${item.priceVBucks.toFixed(1)}`);
    for (const alternate of item.alternateOffers ?? []) {
      const alternateIdentity = derivePublicIdentity(alternate, config, 'alternate_offer', item);
      push(`    ${alternateIdentity.priceStem}_price<public>:float = ${alternate.priceVBucks.toFixed(1)}`);
    }
  }
  for (const bundle of bundles) {
    const identity = derivePublicIdentity(bundle, config, 'bundle');
    push(`    ${identity.priceStem}_price<public>:float = ${bundle.priceVBucks.toFixed(1)}`);
  }
  push('');

  push(`${offersModule}<public> := module:`, `    using { ${infoModule} }`, `    using { ${entModule} }`, `    using { ${priceModule} }`, '');
  const hasRuntimePrice = entitlements.some(item => dynamicPriceEnabled(item.dynamicOffer) || (item.alternateOffers ?? []).some(offer => dynamicPriceEnabled(offer.dynamicOffer)))
    || bundles.some(bundle => dynamicPriceEnabled(bundle.dynamicOffer));
  if (hasRuntimePrice) push(...sharedRuntimePriceValidationLines());
  for (const item of entitlements) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    push(offerClass(identity.offerStem!, identity.paths.metadata!, identity.entitlementStem!, priceModule, identity.priceStem!, item.iconTexture, item.offerRestrictions));
    if (dynamicPriceEnabled(item.dynamicOffer)) {
      push(dynamicOfferClass(identity.offerStem!, identity.paths.metadata!, identity.entitlementStem!, priceModule, identity.priceStem!, item.iconTexture, item.offerRestrictions));
    }
    for (const alternate of item.alternateOffers ?? []) {
      const alternateIdentity = derivePublicIdentity(alternate, config, 'alternate_offer', item);
      push(offerClass(alternateIdentity.offerStem!, alternateIdentity.paths.metadata!, identity.entitlementStem!, priceModule, alternateIdentity.priceStem!, alternate.iconTexture, alternate.restrictions));
      if (dynamicPriceEnabled(alternate.dynamicOffer)) {
        push(dynamicOfferClass(alternateIdentity.offerStem!, alternateIdentity.paths.metadata!, identity.entitlementStem!, priceModule, alternateIdentity.priceStem!, alternate.iconTexture, alternate.restrictions));
      }
    }
  }

  for (const item of entitlements) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    if (dynamicPriceEnabled(item.dynamicOffer)) push(...directRuntimeOfferLines(item.verseKey, offersModule, identity.apiStem, identity.offerStem));
    for (const alternate of item.alternateOffers ?? []) {
      const alternateIdentity = derivePublicIdentity(alternate, config, 'alternate_offer', item);
      if (dynamicPriceEnabled(alternate.dynamicOffer)) push(...directRuntimeOfferLines(alternate.verseKey, offersModule, alternateIdentity.apiStem, alternateIdentity.offerStem));
    }
  }
  for (const bundle of bundles) {
    if (isDynamicBundle(bundle) && !dynamicRemainingEntry(bundle) && !hasRuntimeBundleValues(bundle)) continue;
    const bundleSource = generatedBundleOffer(bundle, config);
    const entries = bundle.items.map(entry => `(${resolveBundleEntry(entry, entitlements, bundles, config)}, ${entry.quantity})`).join(', ');
    if (!isDynamicBundle(bundle)) push(bundleOfferClass(bundleSource, `array{${entries}}`));
    else if (dynamicRemainingEntry(bundle)) push(bundleOfferClass(bundleSource, `array{${entries}}`));
    if (dynamicRemainingEntry(bundle) && !hasRuntimeBundleValues(bundle)) {
      push(
        bundleOfferClass(bundleSource, 'array{}', '_dynamic'),
      );
    } else if (hasRuntimeBundleValues(bundle)) {
      push(dynamicBundleOfferClass(bundleSource));
    }
  }

  // Runtime-configured bundles deliberately expose only the configured
  // entitlement shape. Project Verse supplies values; UTM owns construction
  // and preflight validation of the Marketplace offer.
  for (const bundle of bundles.filter(hasRuntimeBundleValues)) {
    const identity = derivePublicIdentity(bundle, config, 'bundle');
    const pascal = identity.apiStem;
    const optionType = `${pascal}RuntimeOptions`;
    const dynamicEntries = runtimeBundleEntries(bundle);
    const limits = runtimeBundleLimits(bundle, entitlements, bundles);
    push(`    ${optionType}<public> := struct:`);
    if (dynamicPriceEnabled(bundle.dynamicOffer)) push('        PriceVBucks:float');
    for (const entry of dynamicEntries) {
      const key = entry.entitlementId
        ? entitlements.find(item => item.id === entry.entitlementId)?.verseKey ?? entry.entitlementId
        : entry.bundleId
          ? bundles.find(candidate => candidate.id === entry.bundleId)?.verseKey ?? entry.bundleId
          : 'entry';
      const referencedItem = entry.entitlementId ? entitlements.find(item => item.id === entry.entitlementId) : undefined;
      const referencedBundle = entry.bundleId ? bundles.find(candidate => candidate.id === entry.bundleId) : undefined;
      const referencedIdentity = referencedItem
        ? derivePublicIdentity(referencedItem, config, 'entitlement')
        : referencedBundle
          ? derivePublicIdentity(referencedBundle, config, 'bundle')
          : undefined;
      push(`        ${referencedIdentity?.apiStem ?? toVerseApiStem(key)}Quantity:int`);
    }
    const runtimePriceLines = dynamicPriceEnabled(bundle.dynamicOffer)
      ? [
          `    Make${pascal}DynamicOffer<public>(Options:${optionType})<transacts>:?offer =`,
          '        if (IsValidRuntimePrice(Options.PriceVBucks) = false):',
          '            return false',
        ]
      : [
          `    Make${pascal}DynamicOffer<public>(Options:${optionType})<transacts>:?offer =`,
        ];
    push('',
      ...runtimePriceLines,
    );
    for (const entry of dynamicEntries) {
      const key = entry.entitlementId
        ? entitlements.find(item => item.id === entry.entitlementId)?.verseKey ?? entry.entitlementId
        : entry.bundleId
            ? bundles.find(candidate => candidate.id === entry.bundleId)?.verseKey ?? entry.bundleId
            : 'entry';
      const maximum = limits.get(entry.entitlementId ?? '');
      if (maximum === undefined) throw new Error('Cannot determine the runtime quantity limit.');
      const referencedItem = entry.entitlementId ? entitlements.find(item => item.id === entry.entitlementId) : undefined;
      const referencedBundle = entry.bundleId ? bundles.find(candidate => candidate.id === entry.bundleId) : undefined;
      const referencedIdentity = referencedItem
        ? derivePublicIdentity(referencedItem, config, 'entitlement')
        : referencedBundle
          ? derivePublicIdentity(referencedBundle, config, 'bundle')
          : undefined;
      const field = `${referencedIdentity?.apiStem ?? toVerseApiStem(key)}Quantity`;
      push(
        `        if (Options.${field} < 0 or Options.${field} > ${maximum}):`,
        '            return false',
      );
    }
    push('        var RuntimeOffers:[]tuple(offer, int) = array{}');
    for (const entry of bundle.items) {
      const behavior = bundleQuantityBehavior(bundle, entry);
      const reference = resolveBundleEntry(entry, entitlements, bundles, config);
      if (behavior === 'runtime') {
        const key = entry.entitlementId
          ? entitlements.find(item => item.id === entry.entitlementId)?.verseKey ?? entry.entitlementId
          : entry.bundleId
            ? bundles.find(candidate => candidate.id === entry.bundleId)?.verseKey ?? entry.bundleId
            : 'entry';
        const referencedItem = entry.entitlementId ? entitlements.find(item => item.id === entry.entitlementId) : undefined;
        const referencedBundle = entry.bundleId ? bundles.find(candidate => candidate.id === entry.bundleId) : undefined;
        const referencedIdentity = referencedItem
          ? derivePublicIdentity(referencedItem, config, 'entitlement')
          : referencedBundle
            ? derivePublicIdentity(referencedBundle, config, 'bundle')
            : undefined;
        const field = `${referencedIdentity?.apiStem ?? toVerseApiStem(key)}Quantity`;
        push(`        if (Options.${field} > 0):`, `            set RuntimeOffers += array{(${reference}, Options.${field})}`);
      } else {
        push(`        set RuntimeOffers += array{(${reference}, ${entry.quantity})}`);
      }
    }
    push(
      '        if (RuntimeOffers.Length = 0):',
      '            return false',
      `        option{${offersModule}.${identity.offerStem}_dynamic_offer{${dynamicPriceEnabled(bundle.dynamicOffer) ? 'Price := MakePriceVBucks(Options.PriceVBucks), ' : ''}Offers := RuntimeOffers}}`,
      '',
    );
  }

  const editableFields = editableDescriptors(entitlements, config, offerDisplayGroups);
  push(...editableMetadataLines(editableFields));
  const callbackSubscriptionType = `${deviceClass}_event_subscription`;
  push(
    '# A UTM callback handle, independent of native event.Subscribe (UEFN 43.00).',
    `${callbackSubscriptionType}<public> := class:`,
    '    var IsCancelled:logic = false',
    '    CancelSignal:event() = event(){}',
    '    Cancel<public>():void =',
    '        if (not IsCancelled?):',
    '            set IsCancelled = true',
    '            CancelSignal.Signal()',
    '',
  );
  push(
    `${deviceClass}_inventory_listener := class:`,
    `    OwnerDevice:${deviceClass}`,
    '    ListenerVisit:int',
    '    OnChange(Player:player, Changes:[]entitlement_change(entitlement)):void =',
    '        OwnerDevice.OnEntitlementsChanged(Player, Changes, ListenerVisit)',
    '',
  );
  push(`${deviceClass} := class(creative_device):`, '');
  push(...debugEditableLines(), '');
  if (editableFields.some(field => field.rootCategory === 'entitlements')) push('    # Entitlement Purchase Bindings');
  for (const field of editableFields.filter(candidate => candidate.rootCategory === 'entitlements')) push(...editableAttributeLines(field), '');
  if (editableFields.some(field => field.rootCategory === 'storefronts')) push('    # Storefront Bindings');
  for (const field of editableFields.filter(candidate => candidate.rootCategory === 'storefronts')) push(...editableAttributeLines(field), '');
  const allOffersStoreButtons = storefrontEditableName('AllOffersStore', 'openButtons');

  push(
    '    var EntitlementChangeSubscriptions:[player]?cancelable = map{}',
    '    var PlayerJoinSubscription:?cancelable = false',
    '    var PlayerLeftSubscription:?cancelable = false',
    '    var DeviceSubscriptions:[]cancelable = array{}',
    '    var MarketplaceUIInFlight:[player]logic = map{}',
    '    # Visits and debit requests share a device-wide sequence. Earlier requests belong to a previous visit.',
    '    var TransactionSequence:int = 0',
    '    var TransactionVisits:[player]tuple(int, int) = map{}',
    '    var TransactionCallbacksEnded:logic = false',
    '    TransactionCallbacksEndSignal:event() = event(){}',
    `    UEMLogger:log = log{Channel := ${UEM_LOG_CHANNEL}}`,
    '',
  );
  push(
    '    CurrentVisit(Player:player)<transacts>:int =',
    '        if (State := TransactionVisits[Player]) then State(0) else 0',
    '',
    '    ChangeVersion(Player:player)<transacts>:int =',
    '        if (State := TransactionVisits[Player]) then State(1) else 0',
    '',
    '    IsCurrentVisit(Player:player, Visit:int)<transacts><decides>:void =',
    '        not TransactionCallbacksEnded?',
    '        Visit > 0',
    '        CurrentVisit(Player) = Visit',
    '        Player.IsActive[]',
    '',
    '    # Registration starts eagerly; callbacks must not suspend. Late subscribers receive future notifications only.',
    `    SubscribeTransactionEvent(Source:event(tuple(player, int)), Callback(:tuple(player, int)):void):${callbackSubscriptionType} =`,
    `        Subscription := ${callbackSubscriptionType}{}`,
    '        if (TransactionCallbacksEnded?):',
    '            Subscription.Cancel()',
    '        else:',
    '            spawn{AwaitTransactionCallback(Source, Callback, Subscription)}',
    '        Subscription',
    '',
    `    AwaitTransactionCallback(Source:event(tuple(player, int)), Callback(:tuple(player, int)):void, Subscription:${callbackSubscriptionType})<suspends>:void =`,
    '        if (Subscription.IsCancelled? or TransactionCallbacksEnded?):',
    '            return',
    '        race:',
    '            loop:',
    '                Payload := Source.Await()',
    '                if (not Subscription.IsCancelled? and not TransactionCallbacksEnded?):',
    '                    Callback(Payload)',
    '            Subscription.CancelSignal.Await()',
    '            TransactionCallbacksEndSignal.Await()',
    '',
  );
  push(
    '    WarnPendingDebit(Item:string, Reason:string, Request:tuple(int, int, logic, int)):void =',
    '        NativeState := if (Request(2)?) then "confirmed" else "waiting"',
    '        LogWarning("{Item} unsettled at {Reason} request={Request(0)} native={NativeState} remaining={Request(1)} buffered={Request(3)}. Do not replay.")',
    '',
    '    LogDebug(Message:string):void =',
    '        if (EnableDebugLogging?):',
    '            UEMLogger.Print("[UEM][Debug] " + Message, ?Level := log_level.Debug)',
    '',
    '    LogWarning(Message:string):void =',
    '        UEMLogger.Print("[UEM][Warning] " + Message, ?Level := log_level.Warning)',
    '',
    '    LogError(Message:string):void =',
    '        UEMLogger.Print("[UEM][Error] " + Message, ?Level := log_level.Error)',
    '',
  );
  for (const item of entitlements) {
    const pascal = derivePublicIdentity(item, config, 'entitlement').apiStem;
    push(
      `    ${pascal}_GrantedSignal:event(tuple(player, int)) = event(tuple(player, int)){}`,
      `    ${pascal}_RemovedSignal:event(tuple(player, int)) = event(tuple(player, int)){}`,
      `    ${pascal}_ReconciledSignal:event(tuple(player, int)) = event(tuple(player, int)){}`,
      `    Await${pascal}GrantedEvent<public>()<suspends>:tuple(player, int) = ${pascal}_GrantedSignal.Await()`,
      `    Await${pascal}RemovedEvent<public>()<suspends>:tuple(player, int) = ${pascal}_RemovedSignal.Await()`,
      `    Await${pascal}ReconciledEvent<public>()<suspends>:tuple(player, int) = ${pascal}_ReconciledSignal.Await()`,
      ...['Granted', 'Removed', 'Reconciled'].map(kind => `    Subscribe${pascal}${kind}Event<public>(Callback(:tuple(player, int)):void):${callbackSubscriptionType} = SubscribeTransactionEvent(${pascal}_${kind}Signal, Callback)`),
      ...(item.itemType === 'consumable'
        ? [
          `    ${pascal}_ConsumedSignal:event(tuple(player, int)) = event(tuple(player, int)){}`,
          `    Await${pascal}ConsumedEvent<public>()<suspends>:tuple(player, int) = ${pascal}_ConsumedSignal.Await()`,
          `    Subscribe${pascal}ConsumedEvent<public>(Callback(:tuple(player, int)):void):${callbackSubscriptionType} = SubscribeTransactionEvent(${pascal}_ConsumedSignal, Callback)`,
          `    # Each request stores (id, authoritative quantity still expected, native success, matched quantity awaiting success).`,
          `    var ${pascal}_PendingConsumeIntents:[player][]tuple(int, int, logic, int) = map{}`,
        ]
        : []),
    );
  }
  push('');

  push(
    '    OnBegin<override>()<suspends>:void =',
    '        LogDebug("Device lifecycle started.")',
    '        JoinSubscription := GetPlayspace().PlayerAddedEvent().Subscribe(OnPlayerAdded)',
    '        set PlayerJoinSubscription = option{JoinSubscription}',
    '        LeftSubscription := GetPlayspace().PlayerRemovedEvent().Subscribe(OnPlayerRemoved)',
    '        set PlayerLeftSubscription = option{LeftSubscription}',
    '        for (Player : GetPlayspace().GetPlayers()):',
    '            OnPlayerAdded(Player)',
  );
  for (const item of entitlements) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    const pascal = identity.apiStem;
    const names = entitlementEditableNames(item.verseKey, identity.apiStem);
    if (item.triggers.generateTriggerBinding) push(`        for (Trigger : ${names.purchaseTriggers}):`, `            Subscription := Trigger.TriggeredEvent.Subscribe(On${pascal}TriggerActivated)`, '            set DeviceSubscriptions += array{Subscription}');
    if (item.triggers.generateButtonBinding) push(`        for (Button : ${names.purchaseButtons}):`, `            Subscription := Button.InteractedWithEvent.Subscribe(On${pascal}ButtonInteracted)`, '            set DeviceSubscriptions += array{Subscription}');
  }
  if (config.generateStorefrontBinding) push(`        for (Button : ${allOffersStoreButtons}):`, '            Subscription := Button.InteractedWithEvent.Subscribe(OnStorefrontButtonInteracted)', '            set DeviceSubscriptions += array{Subscription}');
  for (const group of offerDisplayGroups) {
    const identity = derivePublicIdentity(group, config, 'storefront');
    if (group.generateTriggerBinding) push(`        for (Trigger : ${storefrontEditableName(group.verseKey, 'openTriggers', identity.apiStem)}):`, `            Subscription := Trigger.TriggeredEvent.Subscribe(On${identity.apiStem}TriggerActivated)`, '            set DeviceSubscriptions += array{Subscription}');
  }
  push('');

  push(
    '    OnEnd<override>():void =',
    '        set TransactionCallbacksEnded = true',
    '        TransactionCallbacksEndSignal.Signal()',
    ...entitlements.filter(item => item.itemType === 'consumable').flatMap(item => {
      const stem = derivePublicIdentity(item, config, 'entitlement').apiStem;
      return [
        `        for (${stem}Pending : ${stem}_PendingConsumeIntents, ${stem}Request : ${stem}Pending):`,
        `            WarnPendingDebit("${stem}", "device end", ${stem}Request)`,
      ];
    }),
    '        LogDebug("Device lifecycle ended.")',
    '        if (Subscription := PlayerJoinSubscription?):',
    '            Subscription.Cancel()',
    '        if (Subscription := PlayerLeftSubscription?):',
    '            Subscription.Cancel()',
    '        for (PlayerKey -> MaybeSubscription : EntitlementChangeSubscriptions):',
    '            if (Subscription := MaybeSubscription?):',
    '                Subscription.Cancel()',
    '        for (Subscription : DeviceSubscriptions):',
    '            Subscription.Cancel()',
    '',
    '    OnPlayerAdded(Player:player):void =',
    '        LogDebug("Player added; reconciling entitlements.")',
    '        if (TransactionCallbacksEnded? or CurrentVisit(Player) > 0):',
    '            return',
    '        set TransactionSequence += 1',
    '        if (set TransactionVisits[Player] = (TransactionSequence, 0)) {}',
    '        if (CurrentVisit(Player) <> TransactionSequence):',
    '            LogError("Could not register transaction visit.")',
    '            return',
    `        Listener := ${deviceClass}_inventory_listener{OwnerDevice := Self, ListenerVisit := TransactionSequence}`,
    `        Subscription := GetEntitlementsChangedEvent(Player, ${entModule}.basic_entitlement).Subscribe(Listener.OnChange)`,
    '        if (set EntitlementChangeSubscriptions[Player] = option{Subscription}):',
    '            LogDebug("Entitlement listener registered.")',
    '        else:',
    '            Subscription.Cancel()',
    '            LogError("Could not track the inventory listener. Debits disabled for this visit.")',
    '        spawn{ReconcilePlayerEntitlements(Player, 3)}',
    '',
    '    OnPlayerRemoved(Player:player):void =',
    '        LogDebug("Player removed; releasing runtime state.")',
    '        RemovePlayerSubscription(Player)',
    '        ReleaseMarketplaceUI(Player)',
    '        var ActiveVisits:[player]tuple(int, int) = map{}',
    '        for (Other -> State : TransactionVisits, Other <> Player):',
    '            if (set ActiveVisits[Other] = State) {}',
    '        set TransactionVisits = ActiveVisits',
    ...entitlements.filter(item => item.itemType === 'consumable').map(item => `        Hold${derivePublicIdentity(item, config, 'entitlement').apiStem}ConsumeIntents(Player)`),
    '',
    '    RemovePlayerSubscription(Player:player):void =',
    '        if (Subscription := EntitlementChangeSubscriptions[Player]?):',
    '            Subscription.Cancel()',
    '        var RemainingSubscriptions:[player]?cancelable = map{}',
    '        for (Key -> Value : EntitlementChangeSubscriptions, Key <> Player):',
    '            set RemainingSubscriptions = ConcatenateMaps(RemainingSubscriptions, map{Key => Value})',
    '        set EntitlementChangeSubscriptions = RemainingSubscriptions',
    '',
    '    TryAcquireMarketplaceUI(Player:player):logic =',
    '        if (not IsCurrentVisit[Player, CurrentVisit(Player)]):',
    '            return false',
    '        if (Active := MarketplaceUIInFlight[Player], Active?):',
    '            LogDebug("Marketplace UI request already active for this player.")',
    '            return false',
    '        if (set MarketplaceUIInFlight[Player] = true):',
    '            return true',
    '        LogError("Unable to start Marketplace UI; in-flight state could not be recorded.")',
    '        false',
    '',
    '    ReleaseMarketplaceUI(Player:player):void =',
    '        var RemainingMarketplaceUI:[player]logic = map{}',
    '        for (Key -> Value : MarketplaceUIInFlight, Key <> Player):',
    '            set RemainingMarketplaceUI = ConcatenateMaps(RemainingMarketplaceUI, map{Key => Value})',
    '        set MarketplaceUIInFlight = RemainingMarketplaceUI',
    '',
    '    OnEntitlementsChanged(Player:player, Changes:[]entitlement_change(entitlement), Visit:int):void =',
    '        if (not IsCurrentVisit[Player, Visit]):',
    '            return',
    '        if (set TransactionVisits[Player] = (Visit, ChangeVersion(Player) + 1)) {}',
    '        # A callback may start a debit, but that debit cannot own a change in this batch.',
    '        Cutoff := TransactionSequence',
    '        for (EntitlementChange : Changes, ChangedEntitlement := EntitlementChange.Entitlement):',
    '            if (EntitlementChange.Change > 0):',
  );
  for (const item of entitlements) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    push(`                if (${entModule}.${identity.entitlementStem}_entitlement[ChangedEntitlement]):`, `                    Process${identity.apiStem}Grant(Player, EntitlementChange.Change)`);
  }
  push('            else if (EntitlementChange.Change < 0):');
  for (const item of entitlements) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    push(`                if (${entModule}.${identity.entitlementStem}_entitlement[ChangedEntitlement]):`, `                    Process${identity.apiStem}Removal(Player, 0 - EntitlementChange.Change)`);
  }
  for (const item of entitlements.filter(candidate => candidate.itemType === 'consumable')) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    const pascal = identity.apiStem;
    push(
      `                if (${entModule}.${identity.entitlementStem}_entitlement[ChangedEntitlement]):`,
      `                    Record${pascal}ConsumeDelta(Player, 0 - EntitlementChange.Change, Cutoff)`,
    );
  }
  push('');

  push(
    '    # Managed implementation. Await the generated entitlement delta notifications from your own Verse to apply gameplay effects.',
    '    # Do not edit these handlers; regeneration may replace the managed implementation.',
    '',
  );

  push(
    '    # Grant and Consume return the native Marketplace operation result; true does not mean gameplay state has already been processed.',
    '    # Direct grants bypass offer disclosures and the purchase flow. Use them only for deliberate free grants.',
    '    # Inventory-bearing items may use Granted/Removed or current-state helpers. Immediate-use consumables must use the Consumed event.',
    '    # Consumed is correlated to a pending generated consume intent and emitted only after native success and a matching authoritative negative entitlement delta.',
    '    # A native entitlement removal can have causes other than this helper; unmatched decreases remain Removed only.',
    '',
  );

  for (const item of entitlements) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    const pascal = identity.apiStem;
    const printableName = escapeVerseString(item.name);
    const editableNames = entitlementEditableNames(item.verseKey, identity.apiStem);
    const successfulGrantTriggerLines = item.triggers.generateSuccessTriggerBinding && !(item.itemType === 'consumable' && item.autoConsume)
      ? [
        `        for (Trigger : ${editableNames.successTriggers}):`,
        '            Trigger.Trigger(Player)',
      ]
      : [];
    const successfulConsumeTriggerLines = item.itemType === 'consumable' && item.autoConsume && item.triggers.generateSuccessTriggerBinding
      ? [
        `        for (Trigger : ${editableNames.successTriggers}):`,
        '            Trigger.Trigger(Player)',
      ]
      : [];
    push(
      `    Emit${pascal}Granted(Player:player, Quantity:int):void =`,
      `        ${pascal}_GrantedSignal.Signal((Player, Quantity))`,
      ...successfulGrantTriggerLines,
      '',
      `    Process${pascal}Grant(Player:player, Quantity:int):void =`,
      `        LogDebug("Granted ${printableName} x{Quantity}.")`,
      ...(item.itemType === 'consumable' && item.autoConsume
        ? [`        LogDebug("[AUTO-CONSUME] grant observed key=${item.verseKey} quantity={Quantity}.")`]
        : []),
      `        Emit${pascal}Granted(Player, Quantity)`,
      ...(item.itemType === 'consumable' && item.autoConsume
        ? [`        spawn{AutoConsume${pascal}(Player, Quantity)}`]
        : []),
      '',
      `    Process${pascal}Removal(Player:player, Quantity:int):void =`,
      `        LogDebug("${item.itemType === 'durable' ? 'Ownership removed for' : 'Inventory decreased for'} ${printableName} x{Quantity}; reconcile saved state.")`,
      `        ${pascal}_RemovedSignal.Signal((Player, Quantity))`,
      '',
    );
    if (item.itemType === 'consumable') {
      push(
        `    Queue${pascal}ConsumeIntent(Player:player, Quantity:int):int =`,
        '        Visit := CurrentVisit(Player)',
        '        if (not IsCurrentVisit[Player, Visit] or not EntitlementChangeSubscriptions[Player]?):',
        '            return 0',
        '        var Pending:[]tuple(int, int, logic, int) = array{}',
        `        if (Current := ${pascal}_PendingConsumeIntents[Player]):`,
        '            set Pending = Current',
        '        if (First := Pending[0], First(0) < Visit):',
        `            LogWarning("${pascal} has an unresolved prior visit. Debit blocked.")`,
        '            return 0',
        '        if (Pending.Length > 0):',
        `            LogWarning("${pascal} still awaiting settlement. Debit blocked.")`,
        '            return 0',
        '        set TransactionSequence += 1',
        '        NextId := TransactionSequence',
        '        set Pending = array{(NextId, Quantity, false, 0)}',
        `        if (set ${pascal}_PendingConsumeIntents[Player] = Pending):`,
        '            return NextId',
        `        LogError("${pascal} could not record intent. Debit blocked.")`,
        '        0',
        '',
        `    Remove${pascal}ConsumeIntent(Player:player, RequestId:int):void =`,
        '        var Updated:[]tuple(int, int, logic, int) = array{}',
        `        if (Pending := ${pascal}_PendingConsumeIntents[Player]):`,
        '            for (Request : Pending, Request(0) <> RequestId):',
        '                set Updated += array{Request}',
        `            if (set ${pascal}_PendingConsumeIntents[Player] = Updated) {}`,
        '',
        `    Record${pascal}ConsumeDelta(Player:player, Quantity:int, Cutoff:int):void =`,
        '        Visit := CurrentVisit(Player)',
        '        if (not IsCurrentVisit[Player, Visit]):',
        '            return',
        ...(item.autoConsume
          ? [`        LogDebug("[AUTO-CONSUME] negative delta observed key=${item.verseKey} quantity={Quantity}.")`]
          : []),
        `        if (Pending := ${pascal}_PendingConsumeIntents[Player], Request := Pending[0]):`,
        '            RequestId := Request(0)',
        '            if (RequestId <= Visit or RequestId > Cutoff):',
        '                return',
        '            var RequestedRemaining:int = Request(1)',
        '            MatchedNow := if (RequestedRemaining < Quantity) then RequestedRemaining else Quantity',
        '            set RequestedRemaining -= MatchedNow',
        '            OperationSucceeded := Request(2)',
        '            var BufferedMatched:int = Request(3) + MatchedNow',
        '            var Delivery:int = 0',
        '            if (OperationSucceeded?, BufferedMatched > 0):',
        '                set Delivery = BufferedMatched',
        '                set BufferedMatched = 0',
        '            var Updated:[]tuple(int, int, logic, int) = array{}',
        '            if (RequestedRemaining > 0 or not OperationSucceeded?):',
        '                set Updated = array{(RequestId, RequestedRemaining, OperationSucceeded, BufferedMatched)}',
        `            if (set ${pascal}_PendingConsumeIntents[Player] = Updated):`,
        '                if (Delivery > 0):',
        `                    Emit${pascal}Consumed(Player, Delivery, RequestId)`,
        '            else:',
        `                LogError("${pascal} settlement write failed request={RequestId}. Review required.")`,
        '',
        `    Confirm${pascal}ConsumeIntent(Player:player, RequestId:int):void =`,
        '        Visit := CurrentVisit(Player)',
        `        if (Pending := ${pascal}_PendingConsumeIntents[Player], Request := Pending[0], Request(0) = RequestId):`,
        '            RequestedRemaining := Request(1)',
        '            BufferedMatched := Request(3)',
        '            var Delivery:int = 0',
        '            var Updated:[]tuple(int, int, logic, int) = array{}',
        '            if (not IsCurrentVisit[Player, Visit] or RequestId < Visit):',
        '                set Updated = array{(RequestId, RequestedRemaining, true, BufferedMatched)}',
        `                LogError("${pascal} debit confirmed after exit request={RequestId}. Review required.")`,
        '            else:',
        '                set Delivery = BufferedMatched',
        '                if (RequestedRemaining > 0):',
        '                    set Updated = array{(RequestId, RequestedRemaining, true, 0)}',
        `            if (set ${pascal}_PendingConsumeIntents[Player] = Updated):`,
        '                if (Delivery > 0):',
        `                    Emit${pascal}Consumed(Player, Delivery, RequestId)`,
        '            else:',
        `                LogError("${pascal} settlement write failed request={RequestId}. Review required.")`,
        '',
        `    Hold${pascal}ConsumeIntents(Player:player):void =`,
        `        if (Pending := ${pascal}_PendingConsumeIntents[Player]):`,
        '            if (Pending.Length > 0):',
        '                for (Request : Pending):',
        `                    WarnPendingDebit("${pascal}", "leave", Request)`,
        '                return',
        '            var Kept:[player][]tuple(int, int, logic, int) = map{}',
        `            for (Other -> Requests : ${pascal}_PendingConsumeIntents, Other <> Player):`,
        '                if (set Kept[Other] = Requests) {}',
        `            set ${pascal}_PendingConsumeIntents = Kept`,
        '',
        `    Check${pascal}ConsumeIntent(Player:player, RequestId:int)<suspends>:void =`,
        '        Sleep(30.0)',
        `        if (Pending := ${pascal}_PendingConsumeIntents[Player]):`,
        '            for (Request : Pending, Request(0) = RequestId):',
        `                WarnPendingDebit("${pascal}", "30s", Request)`,
        '',
      );
      push(
        `    Consume${pascal}<public>(Player:player, Quantity:int)<suspends>:logic =`,
        '        if (Quantity > 0):',
        `            RequestId := Queue${pascal}ConsumeIntent(Player, Quantity)`,
        '            if (RequestId <= 0):',
        '                return false',
        `            spawn{Check${pascal}ConsumeIntent(Player, RequestId)}`,
        ...(item.autoConsume
          ? [`            LogDebug("[AUTO-CONSUME] consume requested key=${item.verseKey} quantity={Quantity} request={RequestId}.")`]
          : [`            LogDebug("${pascal} consume requested quantity={Quantity} request={RequestId}.")`]),
        `            Result := ConsumeEntitlement(Player, ${entModule}.${identity.entitlementStem}_entitlement, ?Count := Quantity)`,
        '            if (not Result?):',
        ...(item.autoConsume
          ? [`                LogDebug("[AUTO-CONSUME] native consume result=false key=${item.verseKey} request={RequestId}.")`]
          : []),
        `                Remove${pascal}ConsumeIntent(Player, RequestId)`,
        `                LogError("Consume${pascal} returned false for ${printableName}; no Consumed event will be emitted. request={RequestId} quantity={Quantity}.")`,
        '            else:',
        ...(item.autoConsume
          ? [`                LogDebug("[AUTO-CONSUME] native consume result=true key=${item.verseKey} request={RequestId}.")`]
          : [`                LogDebug("${pascal} native consume result=true request={RequestId}.")`]),
        `                Confirm${pascal}ConsumeIntent(Player, RequestId)`,
        '            return Result',
        `        LogWarning("Consume${pascal} called with a non-positive quantity.")`,
        '        return false',
        '',
      );
      if (item.autoConsume) {
        push(
          `    # Yield one scheduler turn so the authoritative grant callback can finish before native consumption observes inventory state.`,
          `    AutoConsume${pascal}(Player:player, Quantity:int)<suspends>:void =`,
          '        Visit := CurrentVisit(Player)',
          '        Sleep(0.0)',
          '        for (Attempt := 0..12):',
          '            if (not IsCurrentVisit[Player, Visit]):',
          '                return',
          `            if (Pending := ${pascal}_PendingConsumeIntents[Player], Pending.Length > 0):`,
          '                if (Attempt < 12):',
          '                    Sleep(0.25)',
          '            else:',
          `                Result := Consume${pascal}(Player, Quantity)`,
          '                if (not Result?):',
          `                    LogWarning("${pascal} auto-use failed. Recheck inventory before retrying.")`,
          '                return',
          `        LogWarning("${pascal} still busy. Check the target and inventory before recovery.")`,
          '',
        );
      }
      push(
        `    Emit${pascal}Consumed(Player:player, Quantity:int, RequestId:int):void =`,
        ...(item.autoConsume
          ? [`        LogDebug("[AUTO-CONSUME] consumed outcome emitted key=${item.verseKey} quantity={Quantity} request={RequestId}.")`]
          : [`        LogDebug("${pascal} consumed outcome emitted quantity={Quantity} request={RequestId}.")`]),
        `        ${pascal}_ConsumedSignal.Signal((Player, Quantity))`,
        ...successfulConsumeTriggerLines,
        '',
      );
    }
    push(
      `    Grant${pascal}<public>(Player:player, Quantity:int)<suspends>:logic =`,
      '        if (Quantity > 0):',
      `            Result := GrantEntitlement(Player, ${entModule}.${identity.entitlementStem}_entitlement, ?Count := Quantity)`,
      '            if (not Result?):',
      `                LogError("Grant${pascal} returned false for ${printableName}.")`,
      '            return Result',
      `        LogWarning("Grant${pascal} called with a non-positive quantity.")`,
      '        return false',
      '',
    );
  }

  for (const item of entitlements) {
      const identity = derivePublicIdentity(item, config, 'entitlement');
      const pascal = identity.apiStem;
      push(
        `    Get${pascal}Count<public>(Player:player)<suspends>:int =`,
        `        Purchases := GetPurchasedEntitlements(Player, ${entModule}.${identity.entitlementStem}_entitlement)`,
        '        if (Purchase := Purchases[0]):',
        '            return Purchase(1)',
        '        0',
        '',
        `    Has${pascal}<public>(Player:player)<suspends>:logic =`,
        `        OwnedCount := Get${pascal}Count(Player)`,
        '        if (OwnedCount > 0):',
        '            return true',
        '        false',
        '',
      );
  }

  push(
    '    ExecutePurchase(Player:player, OfferToBuy:offer, OfferLabel:string)<suspends>:void =',
    '        Visit := CurrentVisit(Player)',
    '        LogDebug("Opening purchase for {OfferLabel}.")',
    '        LogDebug("[UTM-PROMPT-TRACE] P6 generated purchase entered product={OfferLabel}.")',
    '        LogDebug("[UTM-PROMPT-TRACE] P7 Marketplace invoked product={OfferLabel}.")',
    '        WasPurchased := BuyOffer(Player, OfferToBuy)',
    '        if (WasPurchased?):',
    '            LogDebug("[UTM-PROMPT-TRACE] P8 returned/accepted product={OfferLabel}.")',
    '        else:',
    '            LogDebug("[UTM-PROMPT-TRACE] P8 returned/rejected product={OfferLabel}.")',
    '            LogDebug("Purchase was not completed for {OfferLabel}.")',
    '        if (IsCurrentVisit[Player, Visit]):',
    '            ReleaseMarketplaceUI(Player)',
    '',
    '    ExecuteStorefront(Player:player, OffersToShow:[]offer, Title:message)<suspends>:void =',
    '        Visit := CurrentVisit(Player)',
    '        LogDebug("Opening storefront.")',
    '        ShowOffersDialog(Player, OffersToShow, ?Title := Title)',
    '        LogDebug("Storefront closed.")',
    '        if (IsCurrentVisit[Player, Visit]):',
    '            ReleaseMarketplaceUI(Player)',
    '',
  );

  for (const item of entitlements) {
    const identity = derivePublicIdentity(item, config, 'entitlement');
    const pascal = identity.apiStem;
    const printableName = escapeVerseString(item.name);
    const purchaseEntryName = `Open${pascal}Purchase`;
    const runtimePrice = dynamicPriceEnabled(item.dynamicOffer);
    const defaultRuntimeOptions = runtimePrice
      ? `${offersModule}.${pascal}RuntimeOptions{PriceVBucks := ${priceModule}.${identity.priceStem}_price}`
      : '';
    const purchaseCall = `${purchaseEntryName}(Player${runtimePrice ? `, ${defaultRuntimeOptions}` : ''})`;
    if (item.triggers.generateTriggerBinding) {
      push(
        `    On${pascal}TriggerActivated(MaybeAgent:?agent):void =`,
        `        LogDebug("${pascal} purchase trigger callback received.")`,
        `        if (Agent := MaybeAgent?):`,
        `            if (Player := player[Agent]):`,
        `                ${purchaseCall}`,
        '            else:',
        `                LogDebug("${pascal} purchase trigger did not resolve to a player.")`,
        '        else:',
        `            LogDebug("${pascal} purchase trigger had no agent.")`,
        '',
      );
    }
    if (item.triggers.generateButtonBinding) {
      push(
        `    On${pascal}ButtonInteracted(Agent:agent):void =`,
        `        LogDebug("${pascal} purchase button interaction received.")`,
        `        if (Player := player[Agent]):`,
        `            ${purchaseCall}`,
        '        else:',
        `            LogDebug("${pascal} purchase button did not resolve to a player.")`,
        '',
      );
    }
    if (runtimePrice) {
      push(
        `    ${purchaseEntryName}<public>(Player:player, Options:${offersModule}.${pascal}RuntimeOptions):void =`,
        `        LogDebug("[UTM-PROMPT-TRACE] P4 managed device received key=${escapeVerseString(item.verseKey)} product=${printableName}.")`,
        `        LogDebug("[UTM-PROMPT-TRACE] P5 key/product resolved key=${escapeVerseString(item.verseKey)} product=${printableName}.")`,
        '        Acquired := TryAcquireMarketplaceUI(Player)',
        '        if (Acquired?):',
        `            spawn{ExecuteDynamicPurchase${pascal}(Player, Options)}`,
        '',
        `    ExecuteDynamicPurchase${pascal}(Player:player, Options:${offersModule}.${pascal}RuntimeOptions)<suspends>:void =`,
        `        if (DynamicOffer := ${offersModule}.Make${pascal}DynamicOffer(Options)?):`,
        `            ExecutePurchase(Player, DynamicOffer, "${printableName}")`,
        '        else:',
        `            LogWarning("${printableName} was not opened because its runtime price was invalid.")`,
        '            ReleaseMarketplaceUI(Player)',
        '',
      );
    } else {
      push(
        `    ${purchaseEntryName}<public>(Player:player):void =`,
        `        LogDebug("[UTM-PROMPT-TRACE] P4 managed device received key=${escapeVerseString(item.verseKey)} product=${printableName}.")`,
        `        LogDebug("[UTM-PROMPT-TRACE] P5 key/product resolved key=${escapeVerseString(item.verseKey)} product=${printableName}.")`,
        '        Acquired := TryAcquireMarketplaceUI(Player)',
        '        if (Acquired?):',
        `            spawn{ExecutePurchase(Player, ${offersModule}.${identity.offerStem}_offer{}, "${printableName}")}`,
        '',
      );
    }
    for (const alternate of item.alternateOffers ?? []) {
      const alternateIdentity = derivePublicIdentity(alternate, config, 'alternate_offer', item);
      const altPascal = alternateIdentity.apiStem;
      if (dynamicPriceEnabled(alternate.dynamicOffer)) {
        push(
          `    Open${altPascal}Purchase<public>(Player:player, Options:${offersModule}.${altPascal}RuntimeOptions):void =`,
          '        Acquired := TryAcquireMarketplaceUI(Player)',
          '        if (Acquired?):',
          `            spawn{ExecuteDynamicPurchase${altPascal}(Player, Options)}`,
          '',
          `    ExecuteDynamicPurchase${altPascal}(Player:player, Options:${offersModule}.${altPascal}RuntimeOptions)<suspends>:void =`,
          `        if (DynamicOffer := ${offersModule}.Make${altPascal}DynamicOffer(Options)?):`,
          `            ExecutePurchase(Player, DynamicOffer, "${escapeVerseString(alternate.name)}")`,
          '        else:',
          `            LogWarning("${escapeVerseString(alternate.name)} was not opened because its runtime price was invalid.")`,
          '            ReleaseMarketplaceUI(Player)',
          '',
        );
      } else {
        push(
          `    Open${altPascal}Purchase<public>(Player:player):void =`,
          '        Acquired := TryAcquireMarketplaceUI(Player)',
          '        if (Acquired?):',
          `            spawn{ExecutePurchase(Player, ${offersModule}.${alternateIdentity.offerStem}_offer{}, "${escapeVerseString(alternate.name)}")}`,
          '',
        );
      }
    }
  }

  for (const bundle of bundles) {
    const identity = derivePublicIdentity(bundle, config, 'bundle');
    const pascal = identity.apiStem;
    const printableName = escapeVerseString(bundle.name);
    const dynamicEntry = dynamicRemainingEntry(bundle);
    const purchaseEntryName = `Open${pascal}Purchase`;
    const dynamicItem = dynamicEntry ? entitlements.find(candidate => candidate.id === dynamicEntry.entitlementId) : undefined;
    if (hasRuntimeBundleValues(bundle)) {
      const optionType = `${offersModule}.${pascal}RuntimeOptions`;
      push(
        `    ${purchaseEntryName}<public>(Player:player, Options:${optionType}):void =`,
        '        Acquired := TryAcquireMarketplaceUI(Player)',
        '        if (Acquired?):',
        `            spawn{ExecuteDynamicPurchase${pascal}(Player, Options)}`,
        '',
        `    ExecuteDynamicPurchase${pascal}(Player:player, Options:${optionType})<suspends>:void =`,
        `        if (DynamicOffer := ${offersModule}.Make${pascal}DynamicOffer(Options)?):`,
        `            ExecutePurchase(Player, DynamicOffer, "${printableName}")`,
        '        else:',
        `            LogWarning("${printableName} was not opened because its runtime values were invalid.")`,
        '            ReleaseMarketplaceUI(Player)',
        '',
      );
    } else if (dynamicEntry && dynamicItem) {
      const entry = dynamicEntry;
      const offerReference = `${offersModule}.${resolveBundleEntry(entry, entitlements, bundles, config)}`;
      push(
        `    ${purchaseEntryName}<public>(Player:player):void =`,
        '        Acquired := TryAcquireMarketplaceUI(Player)',
        '        if (Acquired?):',
        `            spawn{ExecuteDynamicPurchase${pascal}(Player)}`,
        '',
        `    ExecuteDynamicPurchase${pascal}(Player:player)<suspends>:void =`,
        '        Visit := CurrentVisit(Player)',
        '        Version := ChangeVersion(Player)',
        `        Purchases := GetPurchasedEntitlements(Player, ${entModule}.${derivePublicIdentity(dynamicItem, config, 'entitlement').entitlementStem}_entitlement)`,
        '        if (not IsCurrentVisit[Player, Visit]):',
        '            return',
        '        if (Version <> ChangeVersion(Player)):',
        '            LogWarning("Inventory changed while calculating the remaining quantity. Try again.")',
        '            ReleaseMarketplaceUI(Player)',
        '            return',
        '        var OwnedCount:int = 0',
        '        if (Purchase := Purchases[0]):',
        '            set OwnedCount = Purchase(1)',
        `        MaxCount := ${entModule}.${derivePublicIdentity(dynamicItem, config, 'entitlement').entitlementStem}_entitlement{}.MaxCount`,
        '        var RemainingCount:int = MaxCount - OwnedCount',
        '        if (RemainingCount < 0):',
        '            set RemainingCount = 0',
        '        if (RemainingCount > 0):',
        `            DynamicOffer := ${offersModule}.${identity.offerStem}_dynamic_offer{Offers := array{(${offerReference}, RemainingCount)}}`,
        `            ExecutePurchase(Player, DynamicOffer, "${printableName}")`,
        '        else:',
        `            LogDebug("${printableName} has no remaining quantity.")`,
        '            ReleaseMarketplaceUI(Player)',
        '',
      );
    } else if (getBundleBehavior(bundle).mode === 'invalid') {
      push(
        `    ${purchaseEntryName}<public>(Player:player):void =`,
        '        Acquired := TryAcquireMarketplaceUI(Player)',
        '        if (Acquired?):',
        `            LogError("${escapeVerseString(bundle.name)} has an invalid ${bundle.dynamicRemaining ? 'dynamic remaining' : 'dynamic quantity'} configuration.")`,
        '            ReleaseMarketplaceUI(Player)',
        '',
      );
    } else {
      push(
        `    ${purchaseEntryName}<public>(Player:player):void =`,
        '        Acquired := TryAcquireMarketplaceUI(Player)',
        '        if (Acquired?):',
        `            spawn{ExecutePurchase(Player, ${offersModule}.${identity.offerStem}_offer{}, "${printableName}")}`,
        '',
      );
    }
  }

  const allOffers = storefrontReferences(storefrontMembership.allOffers, entitlements, bundles, offersModule, config);
  push('    AllOffersStoreTitle<localizes>:message = "All Offers"', '');
  push('    ShowAllOffers(Player:player)<suspends>:void =');
  if (allOffers.length) push(`        ExecuteStorefront(Player, array{${allOffers.join(', ')}}, AllOffersStoreTitle)`);
  else push('        LogWarning("No transaction offers are configured.")', '        ReleaseMarketplaceUI(Player)');
  push(
    '',
    '    OpenAllOffersStore<public>(Player:player):void =',
    '        Acquired := TryAcquireMarketplaceUI(Player)',
    '        if (Acquired?):',
    '            spawn{ShowAllOffers(Player)}',
    '',
  );
  if (config.generateStorefrontBinding) push(
    '    OnStorefrontButtonInteracted(Agent:agent):void =',
    '        LogDebug("All Offers storefront button interaction received.")',
    '        if (Player := player[Agent]):',
    '            OpenAllOffersStore(Player)',
    '        else:',
    '            LogDebug("All Offers storefront button did not resolve to a player.")',
    '',
  );

  for (const group of offerDisplayGroups) {
    const identity = derivePublicIdentity(group, config, 'storefront');
    const pascal = identity.apiStem;
    const references = storefrontReferences(group.entries, entitlements, bundles, offersModule, config);
    push(
      `    ${pascal}Title<localizes>:message = "${escapeVerseString(group.name)}"`,
      '',
      `    Show${pascal}Offers(Player:player)<suspends>:void =`,
      ...(references.length
        ? [`        ExecuteStorefront(Player, array{${references.join(', ')}}, ${pascal}Title)`]
        : [`        LogWarning("No eligible offers are configured for the ${escapeVerseString(group.name)} storefront.")`, '        ReleaseMarketplaceUI(Player)']),
      '',
      `    Open${pascal}<public>(Player:player):void =`,
      '        Acquired := TryAcquireMarketplaceUI(Player)',
      '        if (Acquired?):',
      `            spawn{Show${pascal}Offers(Player)}`,
      '',
    );
    if (group.generateTriggerBinding) push(
      `    On${pascal}TriggerActivated(MaybeAgent:?agent):void =`,
      `        LogDebug("${pascal} storefront trigger callback received.")`,
      '        if (Agent := MaybeAgent?):',
      '            if (Player := player[Agent]):',
      `                Open${pascal}(Player)`,
      '            else:',
      `                LogDebug("${pascal} storefront trigger did not resolve to a player.")`,
      '        else:',
      `            LogDebug("${pascal} storefront trigger had no agent.")`,
      '',
    );
  }

  push(
    '    # Batch reconciliation uses the Transaction Manager-owned derived base so one Marketplace query covers every managed type.',
    '    # Each concrete subtype is classified locally; missing types remain at zero and still signal their event.',
    '    ReconcilePlayerEntitlements(Player:player, Retries:int)<suspends>:void =',
    '        LogDebug("Reconciliation started for player.")',
  );
  if (entitlements.length > 0) {
    for (const item of entitlements) {
      const pascal = derivePublicIdentity(item, config, 'entitlement').apiStem;
      push(`        var ${pascal}OwnedCount:int = 0`);
    }
    push(
      '        Visit := CurrentVisit(Player)',
      '        Version := ChangeVersion(Player)',
      `        Purchases := GetPurchasedEntitlements(Player, ${entModule}.basic_entitlement)`,
      '        if (not IsCurrentVisit[Player, Visit]):',
      '            return',
      '        if (Version <> ChangeVersion(Player)):',
      '            if (Retries > 0):',
      '                Sleep(0.25)',
      '                if (IsCurrentVisit[Player, Visit]):',
      '                    ReconcilePlayerEntitlements(Player, Retries - 1)',
      '            else:',
      '                LogWarning("Inventory kept changing. Discarded stale reconciliation. Refresh ownership.")',
      '            return',
      '        for (Purchase : Purchases):',
    );
    for (const item of entitlements) {
      const identity = derivePublicIdentity(item, config, 'entitlement');
      const pascal = identity.apiStem;
      push(
        `            if (${entModule}.${identity.entitlementStem}_entitlement[Purchase(0)]):`,
        `                set ${pascal}OwnedCount = ${pascal}OwnedCount + Purchase(1)`,
      );
    }
    for (const item of entitlements) {
      const identity = derivePublicIdentity(item, config, 'entitlement');
      const pascal = identity.apiStem;
      push(`        ${pascal}_ReconciledSignal.Signal((Player, ${pascal}OwnedCount))`);
      if (item.itemType === 'consumable' && item.autoConsume) {
        push(
          `        if (${pascal}OwnedCount > 0):`,
          `            LogWarning("${pascal} held at reconciliation quantity={${pascal}OwnedCount}. Verify target before recovery.")`,
        );
      }
      if (item.itemType === 'durable' && item.triggers.generateOwnershipConfirmedTriggerBinding) {
        const names = entitlementEditableNames(item.verseKey, identity.apiStem);
        push(
          `        if (${pascal}OwnedCount > 0):`,
          `            for (Trigger : ${names.ownershipConfirmedTriggers}):`,
          '                Trigger.Trigger(Player)',
        );
      }
    }
  }
  push('        LogDebug("Reconciliation completed for player.")', '');

  return lines.join('\n');
}
