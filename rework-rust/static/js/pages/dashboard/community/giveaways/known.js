// What the page knows of the contests of the server: its settings, its
// templates, its saved settings, and what the forms offer to pick.
const root = document.getElementById('giveaways');

export const api = root.dataset.api;
export const known = JSON.parse(root.dataset.known);
export const said = JSON.parse(root.dataset.said);

/** What a contest may keep of the look for itself. */
export const LOOK = [
  'embedColorActive', 'embedColorPending', 'embedColorEnded', 'embedColorValidated',
  'titleTemplate', 'descriptionTemplate', 'footerTemplate', 'thumbnailUrl', 'imageUrl',
  'joinButtonLabel', 'joinButtonEmoji', 'joinButtonStyle',
];

/** The name of a role without its sign; one Discord no longer lists has a name too. */
export const roleName = (id) => (known.roles.find((role) => role.id === id)?.name ?? known.sample.role).replace(/^@/, '');

/** The name of an item, empty when the game no longer has it. */
export const itemName = (id) => known.items.find((item) => item.id === id)?.name ?? '';

/** The roles with more chances, named, as the announcement lists them. */
export const bonusRoles = (entries) => (entries ?? []).filter((entry) => entry.roleId).map((entry) => ({ name: roleName(entry.roleId), weight: entry.weight }));

/** The look in `source`, as fields hold it: nothing is written as an empty text. */
export const lookOf = (source) => Object.fromEntries(LOOK.map((key) => [key, source[key] ?? '']));

/** The look the bot has without settings. Until it says it, the settings in place stand in. */
export const lookOfTheBot = () => Object.fromEntries(LOOK.map((key) => [key, (known.ofTheBot ?? known.config)[key] ?? null]));

const same = (one, other) => JSON.stringify(one ?? null) === JSON.stringify(other ?? null);

/** Where a template takes its look from: nothing kept follows the server, the look of the bot alone makes a plain announcement. */
export function lookFrom(template) {
  const kept = template.styleOverrides ?? {};
  if (Object.keys(kept).length === 0) return 'server';
  const ofTheBot = lookOfTheBot();
  return LOOK.every((key) => same(kept[key], ofTheBot[key])) ? 'plain' : 'custom';
}

/** The first name of `pattern` no one of `names` has yet, `{n}` being its number. */
export function freeName(pattern, names) {
  const taken = new Set(names.map((name) => name.trim().toLowerCase()));
  let number = 1;
  while (taken.has(pattern.replace('{n}', number).toLowerCase())) number += 1;
  return pattern.replace('{n}', number);
}

/** The answer of the bot over what a server has without settings. */
export function settingsIn(answer) {
  return { ...known.untouched, ...(answer.defaults ?? known.ofTheBot ?? {}), ...answer.config, bonusEntries: answer.config.bonusEntries ?? [] };
}

/** A template waits for a real prize: it was made from saved settings. */
export const awaitsPrize = (template) => known.prizesToSet.includes(template.prize);

/** What the server answered when it refused, or `otherwise`. */
export const whyNot = (error, otherwise) => (typeof error.reason === 'string' && error.reason) || otherwise;
