// What the form of the drops holds, saved or not, and what the bot would do of
// it: the rules of `packages/shared/src/drops/policy.ts` the page shows live.
export const root = document.getElementById('drops');
export const form = document.getElementById('drops-form');
/** `isOn`: the module's own switch; `isRpgOn`; `announcement`: the bot's texts. */
export const state = JSON.parse(root.dataset.state);
export const parts = [...form.querySelectorAll('[data-kind]')];
export const KINDS = parts.map((part) => part.dataset.kind);
export const ITEMS = 'RPG_ITEM';
export const MODES = ['first', 'race', 'window'];
export const partOf = (kind) => parts.find((part) => part.dataset.kind === kind);
/** `label`, `next`, `isModuleOn`, `moduleOff`, `closed` and `unclaimed`. */
export const savedOf = (kind) => JSON.parse(partOf(kind).dataset.state);

export const fill = (text, values) => text.replace(/\{(\w+)\}/g, (hole, key) => values[key] ?? hole);

const valueOf = (field) => (field.type === 'checkbox' ? field.checked
  : 'number' in field.dataset ? (field.value === '' ? null : Number(field.value)) : field.value || null);

function nested(flat) {
  const whole = {};
  for (const [name, value] of flat) {
    const path = name.split('.');
    const last = path.pop();
    path.reduce((part, key) => (part[key] ??= {}), whole)[last] = value;
  }
  return whole;
}

// A member who can't save has their fields turned off: they are read all the same.
const fieldsOf = (within, isOwn) => [...within.elements].filter((field) =>
  field.name && isOwn(field) && !('unsent' in field.dataset) && !field.closest('[data-item]') && (field.type !== 'radio' || field.checked));
const read = (within, isOwn) => nested(fieldsOf(within, isOwn).map((field) => [field.dataset.field ?? field.name, valueOf(field)]));

/** The settings of a kind, as the bot names them. */
export function settingsOf(kind) {
  const part = partOf(kind);
  const items = [...part.querySelectorAll('[data-item="items"]')].map((row) => ({
    itemId: row.querySelector('[name="itemId"]').value,
    weight: valueOf(row.querySelector('[name="weight"]')),
  }));
  return { ...read(part, () => true), items };
}

/** The settings all the kinds share. */
export const sharedSettings = () => read(form, (field) => !field.closest('[data-kind]'));

export const enabledModes = (settings) => MODES.filter((mode) => settings[mode].enabled);
export const isWaiting = (settings) => settings.activity.minMessages !== 0;

/** Why nothing of this kind would fall, if anything. */
export function blockerOf(kind, settings = settingsOf(kind)) {
  if (!savedOf(kind).isModuleOn) return 'MODULE_OFF';
  if (!settings.channelId && !sharedSettings().dropChannelId) return 'NO_CHANNEL';
  if (!enabledModes(settings).length) return 'NO_MODE';
  if (kind !== ITEMS) return null;
  if (!state.isRpgOn) return 'RPG_OFF';
  return settings.items.length ? null : 'NO_ITEMS';
}

/** `on`, `off` or `blocked`: on with nothing to publish isn't on. */
export function stateOf(kind, settings = settingsOf(kind)) {
  if (!settings.enabled || !state.isOn) return 'off';
  return blockerOf(kind, settings) ? 'blocked' : 'on';
}

const tabs = [...root.querySelectorAll('[role="tab"]')];
export const tabOf = (id) => tabs.find((tab) => tab.id === `tab-${id}`);
/** `global`, or the kind whose tab is shown. */
export const shownTab = () => tabs.find((tab) => tab.getAttribute('aria-selected') === 'true').id.slice('tab-'.length);

/** Calls `draw` now, then each time a field or the shown tab changes. */
export function follow(draw) {
  root.addEventListener('drops:changed', draw);
  draw();
}
