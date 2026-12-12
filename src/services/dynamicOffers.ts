import { BundleOffer, BundleOfferItem, BundleQuantityBehavior, DynamicOfferConfig, EntitlementItem } from '../types/entitlement';
import { isValidMarketplacePrice, MARKETPLACE_CONSTRAINTS } from '../constants/marketplaceValidation';

export type RuntimeOfferValue = number;

export type CanonicalBundleMode = 'static' | 'fill-to-max' | 'runtime' | 'invalid';

export interface BundleBehavior {
  mode: CanonicalBundleMode;
  valid: boolean;
  reason?: string;
  fillToMaxEntry?: BundleOfferItem;
  runtimeEntries: BundleOfferItem[];
}

export function dynamicPriceEnabled(value: DynamicOfferConfig | undefined): boolean {
  return value?.priceBehavior === 'runtime';
}

export function bundleQuantityBehavior(bundle: BundleOffer, entry: BundleOfferItem): 'fixed' | BundleQuantityBehavior {
  if (entry.quantityBehavior) return entry.quantityBehavior;
  return bundle.dynamicRemaining ? 'fill-to-max' : 'fixed';
}

/**
 * Resolve legacy dynamicRemaining and the current per-entry representation
 * into one semantic mode. Fill-to-max is deliberately a single-entitlement
 * mode; mixed or multi-entry shapes remain visible as invalid instead of
 * being silently skipped by the generator.
 */
export function getBundleBehavior(bundle: BundleOffer): BundleBehavior {
  const effectiveEntries = bundle.items.map(entry => ({ entry, behavior: bundleQuantityBehavior(bundle, entry) }));
  const fillEntries = effectiveEntries.filter(candidate => candidate.behavior === 'fill-to-max');
  const runtimeEntries = effectiveEntries
    .filter(candidate => candidate.behavior === 'runtime')
    .map(candidate => candidate.entry);
  const hasLegacyFill = bundle.dynamicRemaining === true;
  const hasFill = hasLegacyFill || fillEntries.length > 0;
  const hasRuntimePrice = dynamicPriceEnabled(bundle.dynamicOffer);

  if (hasFill) {
    const fillEntry = fillEntries.length === 1 ? fillEntries[0].entry : undefined;
    const valid = !hasRuntimePrice
      && runtimeEntries.length === 0
      && fillEntries.length === 1
      && bundle.items.length === 1
      && Boolean(fillEntry?.entitlementId)
      && !fillEntry?.bundleId
      && fillEntry?.quantity === 1;
    return {
      mode: valid ? 'fill-to-max' : 'invalid',
      valid,
      reason: valid ? undefined : 'Fill-to-max requires exactly one entitlement entry with quantity 1 and no runtime price or runtime quantity.',
      fillToMaxEntry: fillEntry,
      runtimeEntries,
    };
  }

  if (hasRuntimePrice || runtimeEntries.length > 0) {
    return { mode: 'runtime', valid: true, runtimeEntries };
  }

  return { mode: 'static', valid: true, runtimeEntries: [] };
}

export function hasRuntimeBundleBehavior(bundle: BundleOffer): boolean {
  return getBundleBehavior(bundle).mode !== 'static';
}

export function isDynamicBundle(bundle: BundleOffer): boolean {
  return hasRuntimeBundleBehavior(bundle);
}

export function validateRuntimePrice(value: RuntimeOfferValue): string | undefined {
  if (typeof value !== 'number' || !Number.isFinite(value) || !Number.isSafeInteger(value)) return 'Price must be a whole number of V-Bucks.';
  if (value < MARKETPLACE_CONSTRAINTS.priceMinVBucks || value > MARKETPLACE_CONSTRAINTS.priceMaxVBucks) {
    return `Price must be between ${MARKETPLACE_CONSTRAINTS.priceMinVBucks} and ${MARKETPLACE_CONSTRAINTS.priceMaxVBucks} V-Bucks.`;
  }
  if (!isValidMarketplacePrice(value)) return `Price must use increments of ${MARKETPLACE_CONSTRAINTS.priceStepVBucks} V-Bucks.`;
  return undefined;
}

export function validateRuntimeQuantity(value: number, maximum: number): string | undefined {
  if (!Number.isSafeInteger(value) || value <= 0) return 'Runtime quantity must be a positive whole number.';
  if (value > maximum) return `Runtime quantity cannot exceed the configured maximum of ${maximum.toLocaleString()}.`;
  return undefined;
}

// Runtime placeholders are replaced at checkout. Fixed nested offers still consume
// capacity, including every multiplier along each path to the same entitlement.
export function runtimeBundleLimits(bundle: BundleOffer, entitlements: EntitlementItem[], bundles: BundleOffer[]): Map<string, number> {
  const fixed = new Map<string, number>();
  const visiting = new Set<string>();
  const count = (parent: BundleOffer, multiplier: number) => {
    if (visiting.has(parent.id)) throw new Error('Nested bundle cycle.');
    visiting.add(parent.id);
    for (const entry of parent.items) {
      if (bundleQuantityBehavior(parent, entry) === 'runtime') continue;
      const units = multiplier * entry.quantity;
      if (!Number.isSafeInteger(units) || units < 1) throw new Error('Unsafe fixed bundle quantity.');
      if (entry.entitlementId) {
        const total = (fixed.get(entry.entitlementId) ?? 0) + units;
        if (!Number.isSafeInteger(total)) throw new Error('Fixed bundle quantity overflow.');
        fixed.set(entry.entitlementId, total);
      } else {
        const nested = bundles.find(candidate => candidate.id === entry.bundleId);
        if (!nested || getBundleBehavior(nested).mode === 'runtime') throw new Error('A nested entry requires a fixed offer.');
        count(nested, units);
      }
    }
    visiting.delete(parent.id);
  };
  count(bundle, 1);
  const limits = new Map<string, number>();
  for (const entry of getBundleBehavior(bundle).runtimeEntries) {
    const item = entitlements.find(candidate => candidate.id === entry.entitlementId);
    if (!item || limits.has(item.id)) throw new Error('Runtime entries must reference distinct entitlements.');
    const available = item.maxCount - (fixed.get(item.id) ?? 0);
    if (available < 0) throw new Error('Fixed bundle quantity exceeds the entitlement maximum.');
    limits.set(item.id, available);
  }
  return limits;
}

export function validateRuntimeBundleQuantities(
  bundle: BundleOffer,
  entitlements: EntitlementItem[],
  quantities: Record<string, number>,
  bundles: BundleOffer[] = [],
): string[] {
  const behavior = getBundleBehavior(bundle);
  if (behavior.mode === 'invalid') return [behavior.reason ?? 'Bundle quantity behavior is invalid.'];
  if (behavior.mode === 'fill-to-max') return [];
  let limits: Map<string, number>;
  try {
    limits = runtimeBundleLimits(bundle, entitlements, bundles);
  } catch (error) {
    return [error instanceof Error ? error.message : 'Invalid nested bundle.'];
  }
  const errors: string[] = [];
  let included = 0;
  for (const entry of bundle.items) {
    const behavior = bundleQuantityBehavior(bundle, entry);
    if (behavior === 'fixed') {
      if (entry.quantity > 0) included += 1;
      continue;
    }
    const key = entry.entitlementId ?? entry.bundleId ?? '';
    const quantity = quantities[key];
    if (quantity === undefined) {
      errors.push(`A runtime quantity is required for ${key || 'every dynamic bundle entry'}.`);
      continue;
    }
    if (quantity === 0) continue;
    const error = validateRuntimeQuantity(quantity, limits.get(key) ?? 0);
    if (error) errors.push(`${key}: ${error}`);
    else included += 1;
  }
  if (included === 0) errors.push('A runtime bundle must contain at least one positive-quantity entry.');
  return errors;
}
