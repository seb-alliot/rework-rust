// `components/giveaways/conditions.html`: who may join a contest, condition by
// condition. A row shows only the fields of its kind. The server checks them
// all again: this only serves the screen.
let holder;
let rows;
let template;

const WITH_ROLES = ['roles_all', 'roles_any', 'roles_none'];
const WITH_DAYS = ['account_age', 'member_age'];
const WITH_MIN = ['messages', 'voice_minutes', 'invites', 'level', 'xp', 'coins', 'reputation'];
const WITH_PERIOD = ['messages', 'voice_minutes'];
const WITH_TEXT = ['nickname_contains', 'status_contains'];
/** The parts of a row, and the kinds that show each. */
const PARTS = {
  roles: (type) => WITH_ROLES.includes(type),
  days: (type) => WITH_DAYS.includes(type),
  min: (type) => WITH_MIN.includes(type),
  period: (type) => WITH_PERIOD.includes(type),
  mode: (type) => type === 'booster',
  text: (type) => WITH_TEXT.includes(type),
  guild: (type) => type === 'in_guild',
};

let added = 0;

/** What a kind starts with: only the fields it uses. */
function usual(type, group) {
  const condition = { type, ...(group ? { group } : {}) };
  if (WITH_ROLES.includes(type)) condition.roleIds = [];
  if (WITH_DAYS.includes(type)) condition.days = 30;
  if (WITH_MIN.includes(type)) condition.min = 1;
  if (WITH_PERIOD.includes(type)) condition.period = 'total';
  if (type === 'booster') condition.mode = 'required';
  if (WITH_TEXT.includes(type)) condition.text = '';
  if (type === 'in_guild') condition.guildId = '';
  return condition;
}

/** The server would take it. Otherwise the row says so and isn't sent. */
function isComplete(condition) {
  const { type } = condition;
  if (WITH_ROLES.includes(type)) return (condition.roleIds?.length ?? 0) > 0;
  if (WITH_DAYS.includes(type)) return Number.isInteger(condition.days) && condition.days >= 1;
  if (WITH_MIN.includes(type)) return Number.isInteger(condition.min) && condition.min >= 1;
  if (WITH_TEXT.includes(type)) return Boolean(condition.text?.trim());
  if (type === 'in_guild') return /^\d{15,25}$/.test(condition.guildId ?? '');
  return true;
}

const field = (row, name) => row.querySelector(`[data-field="${name}"]`);
const number = (written) => (written === '' ? null : Number(written));

/** What a row holds, with the fields of its kind only. */
function written(row) {
  const type = field(row, 'type').value;
  const condition = { type };
  if (PARTS.roles(type)) condition.roleIds = [...row.querySelector('select[multiple]').selectedOptions].map((option) => option.value);
  if (PARTS.days(type)) condition.days = number(field(row, 'days').value);
  if (PARTS.min(type)) condition.min = number(field(row, 'min').value);
  if (PARTS.period(type)) condition.period = field(row, 'period').value;
  if (PARTS.mode(type)) condition.mode = field(row, 'mode').value;
  if (PARTS.text(type)) condition.text = field(row, 'text').value;
  if (PARTS.guild(type)) {
    condition.guildId = field(row, 'guildId').value;
    // The name the bot found for that server, kept while its id is.
    if (row.dataset.guildName && row.dataset.guildId === condition.guildId) condition.guildName = row.dataset.guildName;
  }
  const group = field(row, 'group').value.trim();
  if (group) condition.group = group;
  return condition;
}

function show(row) {
  const incomplete = !isComplete(written(row));
  row.classList.toggle('is-incomplete', incomplete);
  row.querySelector('[data-incomplete]').hidden = !incomplete;
}

function rowOf(condition) {
  const row = template.content.firstElementChild.cloneNode(true);
  added += 1;
  for (const name of ['id', 'for', 'aria-describedby']) {
    for (const one of row.querySelectorAll(`[${name}*="NEW"]`)) one.setAttribute(name, one.getAttribute(name).replace('NEW', added));
  }
  const { type } = condition;
  field(row, 'type').value = type;
  for (const [part, isShown] of Object.entries(PARTS)) row.querySelector(`[data-for="${part}"]`).hidden = !isShown(type);
  for (const option of row.querySelector('select[multiple]').options) option.selected = (condition.roleIds ?? []).includes(option.value);
  for (const name of ['days', 'min', 'period', 'mode', 'text', 'guildId', 'group']) {
    if (condition[name] !== undefined && condition[name] !== null) field(row, name).value = condition[name];
  }
  if (condition.guildName) Object.assign(row.dataset, { guildName: condition.guildName, guildId: condition.guildId });
  return row;
}

function place(row, before = null) {
  rows.insertBefore(row, before);
  row.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
  show(row);
  holder.querySelector('[data-none]').hidden = true;
}

/** Works with the rows of `form`, the window the server just drew. */
export function connect(form) {
  holder = form.querySelector('[data-conditions]');
  rows = holder.querySelector('[data-rows-of-conditions]');
  template = holder.querySelector('template');
  holder.addEventListener('click', ({ target }) => {
    if (target.closest('[data-adds-condition]')) place(rowOf(usual('roles_any')));
    const row = target.closest('[data-removes-condition]')?.closest('[data-condition]');
    if (!row) return;
    row.remove();
    holder.querySelector('[data-none]').hidden = rows.childElementCount > 0;
  });
  holder.addEventListener('input', ({ target }) => {
    const row = target.closest('[data-condition]');
    if (row) show(row);
  });
  holder.addEventListener('change', ({ target }) => {
    const row = target.closest('[data-condition]');
    if (!row) return;
    if (target.dataset.field !== 'type') {
      show(row);
      return;
    }
    // The group stays: another kind must not take the row out of its "or".
    place(rowOf(usual(target.value, field(row, 'group').value.trim())), row);
    row.remove();
  });
}

/** Writes `conditions` in place of the rows. */
export function write(conditions) {
  rows.replaceChildren();
  holder.querySelector('[data-none]').hidden = false;
  for (const condition of conditions) place(rowOf(condition));
}

/** What is sent: the complete conditions, each with the fields of its kind. */
export function read() {
  return [...rows.children].map(written).filter(isComplete).map((condition) => {
    const sent = { ...usual(condition.type) };
    for (const key of Object.keys(sent)) sent[key] = condition[key];
    if (condition.type === 'in_guild' && condition.guildName) sent.guildName = condition.guildName;
    if (condition.group) sent.group = condition.group;
    return sent;
  });
}

/** The rules of the server, as the conditions a contest starts with. */
export function ofTheServer(config) {
  const conditions = [];
  if (config.requiredRoleIds?.length) conditions.push({ type: 'roles_any', roleIds: [...config.requiredRoleIds] });
  if (config.blockedRoleIds?.length) conditions.push({ type: 'roles_none', roleIds: [...config.blockedRoleIds] });
  if (config.minAccountAgeDays) conditions.push({ type: 'account_age', days: config.minAccountAgeDays });
  if (config.minMemberAgeDays) conditions.push({ type: 'member_age', days: config.minMemberAgeDays });
  if (config.minLevel) conditions.push({ type: 'level', min: config.minLevel });
  return conditions;
}
