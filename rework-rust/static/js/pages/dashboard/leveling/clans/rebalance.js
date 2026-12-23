// Members moved towards the smaller clans: `components/clans/rebalance.html`.
// The bot works out the plan; any setting changed afterwards takes the plan
// away, so that nothing but what is shown is ever launched.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const form = document.getElementById('clan-rebalance-form');
const dialog = form.closest('dialog');
const text = JSON.parse(form.dataset.texts);
const clans = JSON.parse(form.dataset.clans);
const { api, word } = form.dataset;
const language = document.documentElement.lang;
const LARGEST_SEED = 2_147_483_647;
const REASONS = {
  leader: 'clan_rebalance_excl_leader',
  open_bet: 'clan_rebalance_excl_open_bet',
  protected: 'clan_rebalance_excl_protected',
  excluded: 'clan_rebalance_excl_manual',
  split_accounts: 'clan_rebalance_excl_split',
  multi_clan: 'clan_rebalance_excl_multi',
};

const find = (name) => dialog.querySelector(`[data-${name}]`);
const filled = (name, values = {}) => text[name].replace(/\{(\w+)\}/g, (_, key) => values[key] ?? '');
const made = (tag, className = '', content = '') => Object.assign(document.createElement(tag), { className, textContent: content });
const newSeed = () => Math.floor(Math.random() * LARGEST_SEED);
const nameOf = (id) => clans.find((clan) => clan.id === id)?.name ?? '?';

let excluded = [];
let seed = newSeed();
let plan = null;
let isLoading = false;
let isLaunching = false;
// An answer may come after a setting changed: it is then dropped.
let asked = 0;

const mode = () => form.elements.mode.value;
const targets = () => [...form.querySelectorAll('[name="target"]:checked')].map((box) => box.value);

/** A whole number, zero or more; nothing otherwise. */
function wholeOf(field) {
  const value = field.value === '' ? NaN : Number(field.value);
  return Number.isInteger(value) && value >= 0 ? value : null;
}

const options = () => ({
  targetClanIds: targets(),
  targetSize: wholeOf(form.elements.size),
  protectAbove: wholeOf(form.elements.protect),
  excludedKeys: excluded,
  mode: mode(),
  seed,
});

function say(error = '') {
  const place = find('error');
  place.textContent = error;
  place.hidden = !error;
}

function showState() {
  const hasTargets = targets().length > 0;
  const previews = form.querySelector('[type="submit"]');
  previews.disabled = isLoading || !hasTargets;
  previews.title = hasTargets ? '' : previews.dataset.refused;
  find('previews').textContent = text[isLoading ? 'clan_rebalance_computing' : 'clan_rebalance_preview_btn'];
  find('redraws').hidden = mode() !== 'random' || !plan;
  find('redraws').disabled = isLoading;
  find('most-active').hidden = mode() !== 'most_active';
  for (const button of find('plan').querySelectorAll('button')) button.disabled = isLoading;
  const isConfirmed = form.elements.confirm.value.trim().toUpperCase() === word.toUpperCase();
  const launches = find('launches');
  launches.disabled = !(plan?.moves.length && !isLaunching && !isLoading && isConfirmed);
  launches.textContent = text[isLaunching ? 'clan_rebalance_launching' : 'clan_rebalance_launch_btn'];
}

function basisOf(member) {
  if (member.basis === 'previous') return filled('clan_rebalance_basis_previous', { season: plan.referenceSeason ?? '' });
  return text[member.basis === 'current' ? 'clan_rebalance_basis_current' : 'clan_rebalance_basis_none'];
}

function sizeRow(clan) {
  const row = made('tr');
  const name = made('td', '', clan.name);
  if (clan.isTarget) name.append(' ', made('span', 'clan-plan__target', text.clan_rebalance_target_tag));
  const after = made('td', clan.after > clan.before ? 'is-more' : clan.after < clan.before ? 'is-less' : '', String(clan.after));
  row.append(name, made('td', '', String(clan.before)), after);
  return row;
}

function moveRow(move) {
  const row = made('li');
  if (move.avatarUrl) row.append(Object.assign(made('img'), { src: move.avatarUrl, alt: '' }));
  const name = made('b', '', move.displayName);
  if (move.userIds.length > 1) name.append(' ', made('small', '', filled('clan_rebalance_linked_accounts', { count: move.userIds.length })));
  const path = made('small', '', `${nameOf(move.clanId)} → `);
  path.append(made('span', 'clan-plan__target', nameOf(move.toClanId)));
  const who = made('div', 'clan-moves__who');
  who.append(name, path);
  const figures = made('div', 'clan-moves__figures');
  figures.append(
    made('b', '', filled('clan_rebalance_points', { points: move.points.toLocaleString(language), days: move.presenceDays })),
    made('small', '', basisOf(move)),
  );
  const leaves = made('button', 'btn btn-secondary btn-sm', text.clan_rebalance_exclude_btn);
  Object.assign(leaves, { type: 'button', title: text.clan_rebalance_exclude_title });
  leaves.dataset.excludes = move.key;
  row.append(who, figures, leaves);
  return row;
}

function excludedChip(member) {
  const chip = made('button', 'clan-chip clan-chip--button', `+ ${member.displayName}`);
  Object.assign(chip, { type: 'button', title: text.clan_rebalance_include_title });
  chip.dataset.includes = member.key;
  return chip;
}

function draw() {
  find('plan').hidden = !plan;
  form.elements.size.placeholder = plan ? String(plan.defaultTargetSize) : text.clan_rebalance_size_auto;
  if (plan) {
    const { moves, excludedMembers } = plan;
    find('basis').textContent = plan.mode === 'random' ? text.clan_rebalance_reference_random
      : plan.referenceSeason ? filled('clan_rebalance_reference_previous', { season: plan.referenceSeason })
      : text.clan_rebalance_reference_current;
    find('sizes').replaceChildren(...plan.clans.map(sizeRow));
    find('left-out').replaceChildren(...Object.entries(plan.exclusionCounts ?? {}).map(([reason, count]) =>
      made('span', 'clan-chip', `${text[REASONS[reason]] ?? reason} : ${count}`)));
    find('no-moves').hidden = moves.length > 0;
    find('moves').hidden = moves.length === 0;
    find('moves-count').textContent = filled('clan_rebalance_moves_heading', { count: moves.length });
    find('moves-list').replaceChildren(...moves.map(moveRow));
    find('excluded').hidden = excludedMembers.length === 0;
    find('excluded-list').replaceChildren(...excludedMembers.map(excludedChip));
    find('check').hidden = moves.length === 0;
    find('check-said').textContent = filled('clan_rebalance_confirm_desc', { count: moves.length });
  }
  showState();
}

/** The plan no longer matches the settings. */
function forget() {
  asked += 1;
  isLoading = false;
  plan = null;
  form.elements.confirm.value = '';
  draw();
}

async function preview() {
  if (targets().length === 0) return say(text.clan_rebalance_err_no_target);
  const turn = ++asked;
  isLoading = true;
  say();
  showState();
  try {
    const answer = await send('POST', `${api}/preview`, options());
    if (turn !== asked) return;
    plan = answer;
    form.elements.confirm.value = '';
  } catch (error) {
    if (turn !== asked) return;
    plan = null;
    say((typeof error.reason === 'string' && error.reason) || text.clan_rebalance_err_preview);
  }
  isLoading = false;
  draw();
}

async function launch() {
  if (!plan || find('launches').disabled) return;
  isLaunching = true;
  say();
  showState();
  try {
    const answer = await send('POST', api, {
      ...options(),
      moves: plan.moves.map((move) => ({ key: move.key, fromClanId: move.clanId, toClanId: move.toClanId })),
    });
    if (!answer) throw new Error(text.clan_rebalance_err_run);
    dialog.close();
    notices.success(answer.message);
    location.reload();
  } catch (error) {
    say((typeof error.reason === 'string' && error.reason) || text.clan_rebalance_err_run);
    isLaunching = false;
    showState();
  }
}

form.addEventListener('submit', (event) => {
  event.preventDefault();
  preview();
});
form.addEventListener('change', ({ target }) => {
  if (!['mode', 'target'].includes(target.name)) return;
  excluded = [];
  forget();
});
form.addEventListener('input', ({ target }) => {
  if (['size', 'protect'].includes(target.name)) forget();
  else if (target.name === 'confirm') showState();
});
dialog.addEventListener('click', ({ target }) => {
  const { excludes, includes } = target.closest('button')?.dataset ?? {};
  if (excludes) excluded = [...excluded, excludes];
  else if (includes) excluded = excluded.filter((key) => key !== includes);
  if (excludes || includes) return preview();
  if (target.closest('[data-redraws]')) {
    seed = newSeed();
    excluded = [];
    preview();
  } else if (target.closest('[data-launches]')) launch();
});
// Opened again, it starts from the clans as they are.
dialog.addEventListener('close', () => {
  if (isLaunching) return;
  form.reset();
  excluded = [];
  seed = newSeed();
  say();
  forget();
});
showState();
