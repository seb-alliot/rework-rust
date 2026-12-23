// `/appeal/{guild_id}` (`pages/public_appeal.html`): reads what the member may
// contest, shows where their appeal stands, and sends it or their answer to
// the staff.
import { send } from 'kotbo/send';
import { dressForm, filled, made } from 'kotbo/public-look';

const root = document.querySelector('.pf-root');
const said = JSON.parse(root.dataset.said);
const visitor = JSON.parse(root.dataset.visitor);
const guild = encodeURIComponent(root.dataset.guild);
const part = (name) => root.querySelector(`[data-appeal-${name}]`);
const lang = document.documentElement.lang;

/** The order the bot reads the kinds in: the form of the first one picked wins. */
const KINDS = ['WARN', 'TIMEOUT', 'KICK', 'SOFTBAN', 'TEMP_BAN', 'BAN'];

let data = null;
let isSending = false;
let isSent = false;
let hasAnswered = false;
let picked = [];
const statements = {};
const answers = {};

const day = (iso) => new Date(iso).toLocaleDateString(lang, { day: 'numeric', month: 'long', year: 'numeric' });
const dayAndHour = (iso) => new Date(iso).toLocaleDateString(lang, { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });

const viewer = () => data?.viewer ?? null;
const allowed = () => (viewer()?.eligibility.eligible === true ? viewer().eligibility : null);
const sanctions = () => allowed()?.sanctions ?? [];
const mostPicked = () => allowed()?.maxSelectable ?? 3;
// Without a ban, an appeal that names no sanction is about nothing.
const mustPick = () => Boolean(allowed()) && !allowed().banned;

/** A warning doesn't ask what a ban asks: a form set for a picked kind is shown. */
function activeForm() {
  const byKind = data?.formsByType ?? {};
  const kinds = new Set(picked.map((id) => sanctions().find((one) => one.id === id)?.type).filter(Boolean));
  for (const kind of KINDS) if (kinds.has(kind) && byKind[kind]) return byKind[kind];
  return data?.form ?? null;
}

const asked = (form) => (form?.structure?.fields ?? []).filter((field) => field.type !== 'section_header' && field.type !== 'discord_connect');

function refuse(why) {
  part('refusal').textContent = why;
  part('refusal').hidden = !why;
}

/** The exchanges with the staff in `holder`; whether there are any. */
function thread(holder, appeal, withAnswer) {
  const line = (isStaff, content, at) => made('div', { class: isStaff ? 'pa-thread__staff' : '' },
    made('header', {}, made('span', {}, isStaff ? said.pa_staff : said.pa_you), at ? made('span', {}, dayAndHour(at)) : null),
    made('p', {}, content));
  const lines = [];
  if (appeal?.messages?.length) lines.push(...appeal.messages.map((one) => line(one.author === 'staff', one.content, one.createdAt)));
  else if (appeal?.infoRequest) {
    lines.push(line(true, appeal.infoRequest));
    if (withAnswer && appeal.infoResponse) lines.push(line(false, appeal.infoResponse));
  }
  holder.replaceChildren(...lines);
  return lines.length > 0;
}

function control(field) {
  const options = field.options ?? [];
  if (field.type === 'multiple_choice' || field.type === 'checkboxes') {
    const isMulti = field.type === 'checkboxes';
    return made('div', { class: 'pf-choices' }, options.map((option) => {
      const isOn = isMulti ? (answers[field.id] ?? []).includes(option) : answers[field.id] === option;
      const input = made('input', { type: isMulti ? 'checkbox' : 'radio', name: field.id, value: option, checked: isOn });
      input.addEventListener('change', () => {
        if (!isMulti) answers[field.id] = option;
        else {
          const held = answers[field.id] ?? [];
          answers[field.id] = held.includes(option) ? held.filter((one) => one !== option) : [...held, option];
        }
      });
      return made('label', { class: 'pa-native' }, input, made('span', {}, option));
    }));
  }
  let input;
  if (field.type === 'paragraph') input = made('textarea', { id: field.id, class: 'pf-input', rows: 4, placeholder: field.placeholder ?? '' });
  else if (field.type === 'dropdown') {
    input = made('select', { id: field.id, class: 'pf-input pf-input--boxed' },
      made('option', { value: '', disabled: true }, said.pa_select),
      options.map((option) => made('option', { value: option }, option)));
  } else if (field.type === 'date') input = made('input', { id: field.id, class: 'pf-input', type: 'date' });
  else {
    const type = field.type === 'email' ? 'email' : field.type === 'number' ? 'number' : 'text';
    input = made('input', { id: field.id, class: 'pf-input', type, placeholder: field.placeholder ?? '' });
  }
  input.value = answers[field.id] ?? '';
  input.addEventListener(field.type === 'dropdown' || field.type === 'date' ? 'change' : 'input', () => { answers[field.id] = input.value; });
  return input;
}

/** The questions and the look of the form the picked sanctions call for. */
function drawForm() {
  const form = activeForm();
  const theme = form?.theme ?? null;
  dressForm(root, theme, form?.structure?.headerColor, form?.customCss);
  const banner = part('banner');
  banner.hidden = !theme?.bannerUrl;
  if (theme?.bannerUrl) banner.querySelector('img').src = theme.bannerUrl;
  const logo = theme?.logoUrl || data.guildIcon;
  part('logo').hidden = !logo;
  if (logo) part('logo').src = logo;
  const welcome = data.welcomeText || theme?.welcomeText;
  part('welcome').textContent = welcome ?? '';
  part('welcome').hidden = !welcome;
  part('confirmation').textContent = theme?.confirmationText || said.pa_sent_desc;
  part('fields').replaceChildren(...asked(form).map((field) => made('div', { class: 'pf-card pf-field', data: { field: field.id } },
    made('label', { htmlFor: field.id, class: 'pf-field__label' }, field.label, field.required ? made('span', { class: 'pf-field__required' }, '*') : null),
    field.description ? made('p', { class: 'pf-field__description' }, field.description) : null,
    control(field),
    made('p', { class: 'pf-error', hidden: true }))));
}

function drawSanctions() {
  part('sanction-list').replaceChildren(...sanctions().map((sanction) => {
    const isPicked = picked.includes(sanction.id);
    const box = made('input', { type: 'checkbox', checked: isPicked });
    box.addEventListener('change', () => {
      if (picked.includes(sanction.id)) picked = picked.filter((one) => one !== sanction.id);
      else if (picked.length >= mostPicked()) {
        refuse(filled(said.pa_max_sanctions, { count: mostPicked() }));
        box.checked = false;
        return;
      } else {
        refuse('');
        picked = [...picked, sanction.id];
      }
      drawSanctions();
      drawForm();
    });
    const about = ` · ${day(sanction.createdAt)}${sanction.moderatorTag ? ` · ${sanction.moderatorTag}` : ''}`;
    const statement = made('textarea', { class: 'pf-input', rows: 3, maxLength: 1500, placeholder: said.pa_statement_placeholder, value: statements[sanction.id] ?? '' });
    statement.setAttribute('aria-label', said.pa_statement_placeholder);
    statement.addEventListener('input', () => { statements[sanction.id] = statement.value; });
    return made('div', { class: `pa-sanction${isPicked ? ' pa-sanction--picked' : ''}` },
      made('label', {}, box, made('span', {}, made('b', {}, `${sanction.typeLabel} `, made('small', {}, about)), made('em', {}, sanction.reason))),
      isPicked ? statement : null);
  }));
}

/** Which of the page's states the member is in, in the order the Svelte page told them apart. */
function stateOf() {
  if (!visitor) return 'sign-in';
  if (isSent) return 'sent';
  const latest = viewer()?.latestAppeal;
  if (latest?.status === 'NEEDS_INFO' && !hasAnswered) return 'asked';
  if (hasAnswered || latest?.status === 'PENDING') return 'pending';
  if (viewer() && viewer().eligibility.eligible === false) {
    const why = viewer().eligibility.blockedBy;
    return ['not_banned', 'blacklisted', 'cooldown', 'nothing_to_appeal'].includes(why) ? why : 'active_appeal';
  }
  if (allowed() && activeForm()) return 'form';
  return 'no-form';
}

function draw() {
  const state = stateOf();
  for (const one of root.querySelectorAll('[data-appeal-state]')) one.hidden = one.dataset.appealState !== state;
  document.title = filled(said.pa_head_title, { server: data.guildName ?? 'Kotbo' });
  part('server').textContent = data.guildName ?? '';
  drawForm();

  const latest = viewer()?.latestAppeal ?? null;
  const blocked = viewer()?.eligibility.eligible === false ? viewer().eligibility : null;
  if (state === 'asked') thread(part('asked-thread'), latest, false);
  if (state === 'pending') {
    part('forwarded').hidden = !hasAnswered;
    part('pending').textContent = latest ? filled(said.pa_pending_desc_dated, { date: day(latest.createdAt) }) : said.pa_pending_desc;
    part('history').hidden = !thread(part('pending-thread'), latest, true);
  }
  if (state === 'not_banned') {
    part('account').textContent = viewer().username || viewer().userId;
    const isBack = latest?.status === 'ACCEPTED';
    part('accepted').hidden = !isBack;
    if (isBack) part('accepted').textContent = filled(said.pa_accepted_on, { date: latest.decidedAt ? day(latest.decidedAt) : '' });
  }
  if (state === 'blacklisted') {
    part('reason').hidden = !latest?.decisionReason;
    part('reason').textContent = latest?.decisionReason ? filled(said.pa_reason, { reason: latest.decisionReason }) : '';
  }
  if (state === 'cooldown') {
    part('denied').textContent = latest?.decisionReason ? filled(said.pa_denied_recently_desc_reason, { reason: latest.decisionReason }) : said.pa_denied_recently_desc;
    part('cooldown').hidden = !blocked?.cooldownEndsAt;
    if (blocked?.cooldownEndsAt) part('until').textContent = day(blocked.cooldownEndsAt);
  }
  if (state === 'form') {
    part('who').textContent = filled(said.pa_logged_in_as, { name: viewer().username || visitor.username });
    const reason = allowed().banReason;
    let found = said.pa_ban_confirmed;
    if (reason) found = filled(said.pa_ban_confirmed_reason, { reason });
    else if (mustPick()) found = filled(said.pa_sanctions_found, { count: sanctions().length });
    part('found').textContent = found;
    part('sanctions').hidden = sanctions().length === 0;
    part('must-pick').hidden = !mustPick();
    part('pick-hint').textContent = filled(said.pa_pick_sanctions_desc, { count: mostPicked() });
    drawSanctions();
  }
}

function check() {
  if (mustPick() && picked.length === 0) {
    refuse(said.pa_select_sanction);
    return false;
  }
  const fields = asked(activeForm());
  let isRight = true;
  for (const card of part('fields').children) {
    const field = fields.find((one) => one.id === card.dataset.field);
    const value = answers[field.id];
    const isMissing = Boolean(field.required) && (!value || (Array.isArray(value) && value.length === 0));
    card.classList.toggle('pf-field--wrong', isMissing);
    card.querySelector('.pf-error').textContent = isMissing ? said.pa_field_required : '';
    card.querySelector('.pf-error').hidden = !isMissing;
    if (isMissing) isRight = false;
  }
  return isRight;
}

/** Sends `body` at `address` while `button` waits; `true` once it is taken. */
async function sent(button, label, address, body, tell, failure) {
  if (isSending) return false;
  isSending = true;
  tell('');
  button.disabled = true;
  button.textContent = said.pa_sending;
  try {
    await send('POST', `/api/public/appeal/${guild}/${address}`, body);
    return true;
  } catch (error) {
    tell(error instanceof TypeError ? said.pa_server_unreachable : error.reason || failure);
    return false;
  } finally {
    isSending = false;
    button.disabled = false;
    button.textContent = label;
  }
}

async function load() {
  part('loading').hidden = false;
  part('shown').hidden = true;
  try {
    const answer = await fetch(`/api/public/appeal/${guild}`, { headers: { Accept: 'application/json' } });
    if (!answer.ok) throw new Error(String(answer.status));
    data = await answer.json();
  } catch {
    part('missing').hidden = false;
    return false;
  } finally {
    part('loading').hidden = true;
  }
  draw();
  part('shown').hidden = false;
  return true;
}

part('submits').addEventListener('click', async () => {
  if (!check()) return;
  const body = { data: answers, sanctionIds: picked, statements: Object.fromEntries(picked.map((id) => [id, statements[id] ?? ''])) };
  if (!await sent(part('submits'), said.pa_submit, 'submit', body, refuse, said.pa_submit_error)) return;
  isSent = true;
  draw();
  window.scrollTo({ top: 0, behavior: 'smooth' });
});

const response = part('response');
const responds = part('responds');
const whyNot = responds.title;
response.addEventListener('input', () => {
  const isEmpty = !response.value.trim();
  responds.disabled = isEmpty;
  responds.title = isEmpty ? whyNot : '';
});
responds.addEventListener('click', async () => {
  const text = response.value.trim();
  if (!text) return;
  const tell = (why) => {
    part('response-refusal').textContent = why;
    part('response-refusal').hidden = !why;
  };
  if (!await sent(responds, said.pa_send_response, 'info-response', { response: text }, tell, said.pa_send_error)) return;
  hasAnswered = true;
  response.value = '';
  responds.disabled = true;
  await load();
});

part('signs-out').addEventListener('click', async () => {
  await send('POST', '/api/auth/logout').catch(() => {});
  window.location.reload();
});

if (await load()) {
  // The sanction's message links here with `?sanction=<id>`: its line is picked.
  const wanted = new URLSearchParams(window.location.search).get('sanction');
  if (wanted && sanctions().some((one) => one.id === wanted)) {
    picked = [wanted];
    draw();
  }
}
