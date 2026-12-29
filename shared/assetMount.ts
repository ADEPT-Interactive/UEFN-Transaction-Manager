/** Asset mounts can be plugin GUIDs. Verse names inside them remain identifiers. */
export function isProjectMount(name: string): boolean {
  return /^(?:[A-Za-z_][A-Za-z0-9_]*|[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12})$/i.test(name);
}

export function isAssetMount(value: string): boolean {
  return value.startsWith('/') && isProjectMount(value.slice(1));
}

export function isAssetObjectPath(value: string): boolean {
  const slash = value.indexOf('/', 1);
  return slash > 1 && isAssetMount(value.slice(0, slash))
    && /^(?:\/[A-Za-z_][A-Za-z0-9_]*)+\.[A-Za-z_][A-Za-z0-9_]*$/.test(value.slice(slash));
}
