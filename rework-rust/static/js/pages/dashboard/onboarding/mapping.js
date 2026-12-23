// What becomes of each element of the server template: `adopt` what the server has,
// `create` it, or `skip` it. Its key leads to `{ mode, id, auto }`; `auto` for what the
// member hasn't settled. Then what is sent to the bot, and in which order it works.
import { setup } from 'kotbo/onboarding-wizard';

/** The elements a server of that kind gets, without the modules. */
export function elementsFor(plan, theme) {
  const sections = setup.themes.find(({ key }) => key === theme)?.sections ?? [];
  return plan.filter(({ kind, section }) => kind !== 'module' && sections.includes(section));
}

/** What was adopted and is no longer on the server. */
function isGone({ mode, id }, { key, kind }, { matches, inventory }) {
  // `matches` goes further than the inventory, which is limited.
  if (mode !== 'adopt' || matches[key]?.id === id) return false;
  return kind === 'role'
    ? inventory.roles.every((role) => role.id !== id)
    : inventory.channels.every((channel) => channel.id !== id || channel.kind !== kind);
}

/** What Kotbo made itself isn't asked again: an older answer about it no longer holds.
 * A category left empty stays aside. */
const isOutdated = (kept, { kind }, match) => match?.source === 'ref' && kept.id !== match.id
  && !(kind === 'category' && kept.mode === 'skip');

/** What to propose; what the member settled in `previous` is kept. */
export function defaultMapping(template, theme, previous) {
  return Object.fromEntries(elementsFor(template.plan, theme).map((element) => {
    const kept = previous[element.key];
    const match = template.matches[element.key];
    if (kept && !kept.auto && !isGone(kept, element, template) && !isOutdated(kept, element, match)) return [element.key, kept];
    // The names change with the language of the server: what was proposed is looked for
    // again, or a channel would be made twice.
    return [element.key, match ? { mode: 'adopt', id: match.id, auto: true } : { mode: 'create', id: null, auto: true }];
  }));
}

export function isSameMapping(one, other) {
  const keys = Object.keys(one);
  return keys.length === Object.keys(other).length
    && keys.every((key) => other[key]?.mode === one[key].mode && other[key]?.id === one[key].id);
}

/** Without it, its section makes no sense: it is adopted or created. */
export const isSkippable = ({ required }) => !required;

const isElement = ({ kind }) => kind !== 'module';

/** Discord puts channels on a new server, under the names of the template: they are
 * adopted without a question, or they would be made twice. */
export function defaultsMapping(defaults, selection) {
  return Object.fromEntries(Object.entries(defaults ?? {})
    .filter(([key]) => selection.includes(key))
    .map(([key, { id }]) => [key, { mode: 'adopt', id }]));
}

/* What is sent. */

/** Without a mapping: what that kind of server gets. The modules follow their channel,
 * made or already there. */
export function selectionFor(plan, kind, theme, present) {
  const elements = elementsFor(plan, theme).map(({ key }) => key);
  const modules = plan.filter((item) => !isElement(item) && (!item.linkedTo || elements.includes(item.linkedTo)));
  return [
    ...(kind === 'existing' ? elements.filter((key) => !present.includes(key)) : elements),
    ...modules.map(({ key }) => key),
  ];
}

/** With one: all that isn't put aside. What is adopted is in it too, for the bot to use
 * it as it would its own. */
export function selectionFrom(plan, mapping) {
  const isKept = (key) => Boolean(mapping[key]) && mapping[key].mode !== 'skip';
  return plan
    .filter((item) => (isElement(item) ? isKept(item.key) : !item.linkedTo || isKept(item.linkedTo)))
    .map(({ key }) => key);
}

/** The id of what the server has, by element. */
export function adoptionsFrom(mapping) {
  return Object.fromEntries(Object.entries(mapping)
    .filter(([, { mode, id }]) => mode === 'adopt' && id)
    .map(([key, { id }]) => [key, id]));
}

/* What is told of it. */

/** The elements of that purpose the server has already. */
export const alreadyPresent = (plan, theme, present) => elementsFor(plan, theme).filter(({ key }) => present.includes(key));

export function summarize(plan, selection) {
  const count = (...kinds) => plan.filter(({ key, kind }) => kinds.includes(kind) && selection.includes(key)).length;
  return { roles: count('role'), categories: count('category'), channels: count('text', 'voice'), modules: count('module') };
}

export function mappingTally(plan, mapping) {
  const count = (mode) => plan.filter((item) => isElement(item) && mapping[item.key]?.mode === mode).length;
  return { adopted: count('adopt'), created: count('create'), skipped: count('skip') };
}

/** The modules that stay off, and the name of the channel put aside that would hold
 * them. */
export function dormantModules(plan, mapping) {
  return plan
    .filter((item) => !isElement(item) && mapping[item.linkedTo]?.mode === 'skip')
    .map(({ key, name, linkedTo }) => ({ key, name, because: plan.find((item) => item.key === linkedTo)?.name ?? linkedTo }));
}

/** The elements in the order Discord gets them: the roles, then each category followed
 * by its channels. */
export function buildSequence(plan, selection, decisions) {
  const items = plan.filter((item) => isElement(item) && selection.includes(item.key));
  const categories = items.filter(({ kind }) => kind === 'category');
  const channels = items.filter(({ kind }) => kind === 'text' || kind === 'voice');
  const isUnder = (category) => ({ parent }) => parent === category.key;
  return [
    ...items.filter(({ kind }) => kind === 'role'),
    ...categories.flatMap((category) => [category, ...channels.filter(isUnder(category))]),
    ...channels.filter((channel) => !categories.some((category) => isUnder(category)(channel))),
  ].map(({ key, name, kind }) => ({ key, name, kind, isAdopted: decisions[key]?.mode === 'adopt' }));
}
