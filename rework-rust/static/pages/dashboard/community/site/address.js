// The address of a community site, as `packages/shared/src/site/paths.ts`.
const SHORTEST = 3;
const LONGEST = 40;
const RESERVED = new Set([
  'kotbo', 'admin', 'api', 'www', 'dashboard', 'support', 'help', 'aide', 'login',
  'sitemap.xml', 'robots.txt', 'static', 'assets', 'discord', 'staff-kotbo',
]);

/** Lowercase, without accents, words joined by dashes: `packages/shared` `slugify`. */
export function slugified(value) {
  return value.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase()
    .replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '')
    .slice(0, LONGEST).replace(/-+$/g, '');
}

/** Why the bot would refuse the address: `packages/shared` `validateSiteSlug`. */
export function refusalOf(slug) {
  if (slug.length < SHORTEST) return 'tooShort';
  if (slug.length > LONGEST) return 'tooLong';
  // Digits alone would be taken for a Discord id.
  if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(slug) || /^\d+$/.test(slug)) return 'invalid';
  return RESERVED.has(slug) ? 'reserved' : null;
}
