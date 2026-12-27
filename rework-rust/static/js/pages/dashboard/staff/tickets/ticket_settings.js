// The settings of the tickets (`components/tickets/settings.html`): one section at a
// time, what a member still lacks to open a ticket, the kinds of tickets edited in
// their window, and the messages as Discord will show them. The usual value is put
// back for each field that isn't sent: every field is sent, shown or not. The server
// draws the lines added, and all of it once it is saved.
import { isEdited } from 'kotbo/actions';
import { markdownOf } from 'kotbo/markdown';
import { notices } from 'kotbo/notices';

/** Those of the page shown. */
let root;
let form;
let layout;
let kinds;
let texts;

const fill = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => (key in values ? values[key] : whole));

/** A field of the server's settings, outside the kinds. */
function value(name) {
  const field = form.elements.namedItem(name);
  if (!field) return '';
  if (field instanceof RadioNodeList) return field.value;
  return field.type === 'checkbox' ? field.checked : field.value;
}

// ─── Sections ───────────────────────────────────────────────────────────────
function labelOf(id) {
  return root.querySelector(`[data-nav-row="${id}"] .tkc-row__label`)?.textContent ?? '';
}

function showSection(id) {
  for (const section of form.querySelectorAll('[data-section]')) section.hidden = section.dataset.section !== id;
  for (const row of root.querySelectorAll('[data-nav-row]')) {
    const isActive = row.dataset.navRow === id;
    row.classList.toggle('is-active', isActive);
    const link = row.querySelector('a');
    if (isActive) link.setAttribute('aria-current', 'page');
    else link.removeAttribute('aria-current');
  }
  for (const group of root.querySelectorAll('[data-space]')) openSpace(group, Boolean(group.querySelector(`[data-nav-row="${id}"]`)) || (group.hasAttribute('data-open') && !root.querySelector(`[data-space] [data-nav-row="${id}"]`)));
  form.querySelector('[data-sheet-title]').textContent = labelOf(id);
  layout.dataset.view = 'detail';
  history.replaceState(history.state, '', `${root.dataset.tab}?section=${id}`);
}

function openSpace(group, isOpen) {
  group.toggleAttribute('data-open', isOpen);
  group.querySelector('[data-space-toggle]').setAttribute('aria-expanded', String(isOpen));
}

function browse(event) {
  const link = event.target.closest('[data-section-link]');
  if (link) {
    event.preventDefault();
    showSection(link.dataset.sectionLink);
    return;
  }
  if (event.target.closest('[data-back]')) {
    event.preventDefault();
    layout.dataset.view = 'nav';
    history.replaceState(history.state, '', root.dataset.tab);
    return;
  }
  const toggle = event.target.closest('[data-space-toggle]');
  if (toggle) {
    const group = toggle.closest('[data-space]');
    const isOpen = !group.hasAttribute('data-open');
    // One space open at a time.
    for (const other of root.querySelectorAll('[data-space]')) openSpace(other, other === group && isOpen);
  }
}

// ─── Badges and what is missing ─────────────────────────────────────────────
function drawBadges() {
  const { active } = texts;
  const quotas = [value('ticketQuotaOpenEnabled'), value('ticketQuotaCooldownEnabled'), value('ticketQuotaPeriodEnabled'), value('ticketQuotaStaffLoadMode') !== 'OFF', value('ticketQuotaReopenEnabled')].filter(Boolean).length;
  const count = kindRows().length;
  const badges = {
    gatekeeping: value('ticketLockUntilClaim') || value('ticketApprovalEnabled') ? active : '',
    quotas: quotas > 1 ? fill(texts.activeMany, { count: quotas }) : quotas === 1 ? texts.activeOne : '',
    sla: Number(value('ticketSlaFirstResponseMinutes')) || Number(value('ticketSlaResolutionHours')) ? active : '',
    inactivity: value('ticketInactivityEnabled') || value('ticketStaffReminderEnabled') ? active : '',
    hours: openDays().length ? active : '',
    ai: value('ticketAiEnabled') || (hasKey() && value('ticketAiAutoReplyEnabled')) ? active : '',
    kb: value('ticketKbSuggestEnabled') ? active : '',
    recording: value('ticketRecordingNoticeEnabled') ? active : '',
    satisfaction: value('ticketSatisfactionCommentEnabled') || value('ticketSatisfactionLogChannelId') ? active : '',
    archive: value('ticketArchiveCategoryId') || value('ticketHistoryPanelEnabled') ? active : '',
    external: value('ticketWebFormEnabled') || value('ticketInboundEmailEnabled') ? active : '',
    types: String(count),
  };
  for (const badge of root.querySelectorAll('[data-badge-of]')) {
    const shown = badges[badge.dataset.badgeOf] ?? '';
    badge.textContent = shown;
    badge.hidden = !shown;
  }
  form.querySelector('[data-types-desc]').textContent = fill(texts.typesDesc, { count });
}

function drawStatus() {
  const steps = [...root.querySelectorAll('[data-step]')];
  let done = 0;
  for (const step of steps) {
    const isDone = Boolean(value(step.dataset.step));
    done += isDone;
    step.querySelector('[data-done]').hidden = !isDone;
    step.querySelector('[data-todo]').hidden = isDone;
  }
  const isReady = done === steps.length;
  root.querySelector('[data-status-title]').textContent = isReady ? texts.ready : texts.notReady;
  const count = root.querySelector('[data-status-count]');
  count.textContent = fill(texts.progress, { done, total: steps.length });
  count.classList.toggle('is-ready', isReady);
  const bar = root.querySelector('[data-status-bar]');
  bar.style.setProperty('--done', `${(done / steps.length) * 100}%`);
  bar.classList.toggle('is-ready', isReady);
  bar.parentElement.setAttribute('aria-valuenow', String(done));
  const send = root.querySelector('[data-sends-main-panel]');
  send.disabled = !value('ticketChannelId');
  send.title = send.disabled ? send.dataset.reason : '';
}

// ─── Previews ───────────────────────────────────────────────────────────────
const isAddress = (text) => /^https?:\/\/\S+$/.test(text?.trim() ?? '');

function drawPreview(embed, { title, body, color, footer = '', image = '', thumbnail = '', author = '', authorIcon = '' }) {
  const part = (name) => embed.querySelector(`[data-part="${name}"]`);
  embed.style.setProperty('--embed-color', color || '#5865F2');
  part('title').replaceChildren(markdownOf(title));
  part('title').hidden = !title;
  part('body').replaceChildren(markdownOf(body));
  part('footer').textContent = footer;
  part('footer').hidden = !footer;
  part('author-name').textContent = author;
  part('author').hidden = !author;
  for (const [name, address] of [['image', image], ['thumbnail', thumbnail], ['author-icon', authorIcon]]) {
    const picture = part(name);
    picture.hidden = !isAddress(address);
    if (picture.hidden) picture.removeAttribute('src');
    else if (picture.getAttribute('src') !== address.trim()) picture.src = address.trim();
  }
}

/** The welcome message as it will open, with examples in place of its variables. */
function welcome(kind) {
  const own = (name) => (kind ? fieldOf(kind, name).value : '');
  const typeLabel = own('label') || (kindRows()[0] && fieldOf(kindRows()[0], 'label').value) || 'Ticket';
  const filled = (text) => text
    .replaceAll('\\n', '\n')
    .replaceAll('{user}', `@${texts.member}`)
    .replaceAll('{username}', texts.member)
    .replaceAll('{staff_mention}', '@Staff')
    .replaceAll('{type_label}', typeLabel)
    .replaceAll('{ticket_id}', 'a1b2c3')
    .replaceAll('{reason}', texts.reason)
    .replaceAll('{description}', texts.reason);
  return {
    title: filled(own('welcomeTitle') || value('ticketWelcomeTitle') || texts.welcomeTitle),
    body: filled(own('welcomeDesc') || value('ticketWelcomeDesc') || texts.welcomeDesc),
    color: own('embedColor') || value('ticketWelcomeColor') || '#5865F2',
    footer: filled(own('embedFooter') || value('ticketWelcomeFooter') || texts.welcomeFooter),
    image: own('embedImage') || value('ticketWelcomeImage'),
    thumbnail: own('embedThumbnail') || value('ticketWelcomeThumbnail'),
  };
}

/** The kind as the panel lists it. */
const kindLine = (row) => `${fieldOf(row, 'emoji').value || '📩'} **${fieldOf(row, 'label').value}** - ${fieldOf(row, 'description').value}`;

function drawPreviews() {
  drawPreview(form.querySelector('[data-preview="panel"]'), {
    title: value('ticketEmbedTitle') || texts.embedTitle,
    body: (value('ticketEmbedDesc') || texts.embedDesc) + (value('ticketPanelShowTypes') ? `\n\n${kindRows().map(kindLine).join('\n')}` : ''),
    color: value('ticketEmbedColor'),
    footer: value('ticketEmbedFooter'),
    image: value('ticketEmbedImage'),
    thumbnail: value('ticketEmbedThumbnail'),
    author: value('ticketEmbedAuthorName'),
    authorIcon: value('ticketEmbedAuthorIcon'),
  });
  drawPreview(form.querySelector('[data-preview="welcome"]'), welcome(null));
  const seconds = Math.min(30, Math.max(5, Number(value('ticketRecordingNoticeSeconds')) || 10));
  drawPreview(form.querySelector('[data-preview="notice"]'), {
    title: `ℹ️ ${texts.noticeTitle}`,
    body: `${value('ticketRecordingNoticeText').trim() || texts.noticeText}\n\n⏳ ${fill(texts.noticeCountdown, { seconds })}`,
    color: '#5865f2',
  });
}

// ─── Kinds of tickets ───────────────────────────────────────────────────────
const kindRows = () => [...kinds.children].filter((child) => child.matches('[data-row]'));
/** What the names of the fields of a kind start with. */
const startOf = (row) => `ticketTypes_${row.dataset.kind}_`;
/** The fields of the kind itself, its questions left out. */
const fieldsOf = (row) => [...row.querySelectorAll('input, select, textarea')].filter(({ name }) => name.startsWith(startOf(row)) && !name.startsWith(`${startOf(row)}formCustomFields`));
const fieldOf = (row, name) => row.querySelector(`[name="${startOf(row)}${name}"]`);
const questionsOf = (row) => [...row.querySelectorAll('.tkc-question-list > [data-row]')];
const SERVER_QUOTAS = ['ticketQuotaOpenEnabled', 'ticketQuotaCooldownEnabled', 'ticketQuotaPeriodEnabled', 'ticketQuotaReopenEnabled'];

function pill(text, tone) {
  return Object.assign(document.createElement('span'), { className: `tkc-pill${tone ? ` tkc-pill--${tone}` : ''}`, textContent: text });
}

function drawKind(row, at) {
  const label = fieldOf(row, 'label').value.trim();
  row.querySelector('[data-kind-label]').textContent = label || `Type #${at + 1}`;
  row.querySelector('[data-kind-title]').textContent = label || texts.modalTitle;
  const emoji = markdownOf(fieldOf(row, 'emoji').value || '📩');
  row.querySelector('[data-kind-emoji]').replaceChildren(...(emoji.firstChild?.childNodes ?? []));
  const mode = fieldOf(row, 'mode').value;
  const staff = fieldOf(row, 'staffRoleIds').selectedOptions.length;
  const hasForm = fieldOf(row, 'formEnabled').checked;
  const questions = questionsOf(row).length;
  const plural = new Intl.PluralRules(document.documentElement.lang).select(questions) === 'one' ? texts.formOne : texts.formMany;
  row.querySelector('[data-kind-pills]').replaceChildren(
    pill({ CHANNEL: texts.channel, DM: texts.dm, THREAD: texts.thread }[mode] ?? texts.globalMode, { CHANNEL: 'blue', DM: 'violet', THREAD: 'amber' }[mode]),
    pill(staff ? fill(texts.staffCount, { count: staff }) : texts.inheritedStaff, staff ? 'green' : ''),
    pill(hasForm ? fill(plural, { count: questions }) : texts.direct, hasForm ? 'blue' : ''),
  );
  // What the type inherits of the server.
  const effective = mode || value('ticketMode');
  for (const part of row.querySelectorAll('[data-effective-mode]')) {
    const isOff = part.dataset.effectiveMode !== effective;
    part.hidden = isOff;
    part.inert = isOff;
  }
  for (const option of row.querySelectorAll('option[data-inherits]')) option.textContent = fill(texts.inherit, { value: value(option.dataset.inherits) ? texts.enabled : texts.disabled });
  for (const input of row.querySelectorAll('input[data-inherits]')) input.placeholder = fill(texts.inherit, { value: value(input.dataset.inherits) });
  for (const input of row.querySelectorAll('[data-server-default]')) input.placeholder = value(input.dataset.serverDefault);
  for (const input of row.querySelectorAll('[data-follows]')) input.placeholder = fieldOf(row, input.dataset.follows).value;
  const hasQuota = SERVER_QUOTAS.some(value);
  row.querySelector('[data-quotas]').hidden = !hasQuota;
  row.querySelector('[data-no-quota]').hidden = hasQuota;
  row.querySelector('[data-question-count]').textContent = `${questions}/5`;
  row.querySelector('[data-no-questions]').hidden = questions > 0;
  drawPreview(row.querySelector('[data-preview="kind"]'), welcome(row));
}

// ─── A question asked after some answers only ───────────────────────────────
const inQuestion = (question, name) => question.querySelector(`[name$="_${name}"]`);
const choicesIn = (question) => inQuestion(question, 'choices').value.split(',').map((choice) => choice.trim()).filter(Boolean);
const LISTS = ['SELECT', 'RADIO'];

/** Offers `choices` in `select`, `[value, text]` each, without changing what is picked. */
function offer(select, choices) {
  const shown = [...select.options].map((option) => `${option.value}\n${option.text}`).join('\n');
  if (shown === choices.map(([wanted, text]) => `${wanted}\n${text}`).join('\n')) return;
  const picked = select.value;
  select.replaceChildren(...choices.map(([wanted, text]) => new Option(text, wanted, false, wanted === picked)));
}

/** Only an answer picked in a list asked before can decide of a question. */
function drawConditions(row) {
  const before = [];
  for (const question of questionsOf(row)) {
    const style = inQuestion(question, 'style').value;
    const asked = inQuestion(question, 'showIfField');
    const answer = inQuestion(question, 'showIfValue');
    const other = before.find((each) => inQuestion(each, 'id').value === asked.value);
    // Without it, the question would never be asked again.
    if (asked.value && !other) asked.value = answer.value = '';
    offer(asked, [['', texts.always], ...before.map((each) => [inQuestion(each, 'id').value, fill(texts.whenAnswer, { question: inQuestion(each, 'label').value })])]);
    const choices = other ? choicesIn(other) : [];
    if (answer.value && !choices.includes(answer.value)) choices.push(answer.value);
    offer(answer, [['', texts.pickAnswer], ...choices.map((choice) => [choice, choice])]);
    question.querySelector('[data-condition]').hidden = !before.length || ![...LISTS, 'FILE'].includes(style);
    question.querySelector('[data-condition-answer]').hidden = !other;
    if (LISTS.includes(style)) before.push(question);
  }
}

// ─── What depends on several fields ─────────────────────────────────────────
const openDays = () => [...form.querySelectorAll('[data-opens-day]:checked')];
const hasKey = () => document.getElementById('ticket-ai-key').dataset.hasKey === 'true';

function drawDependents() {
  form.querySelector('[data-sla-alerts]').hidden = !Number(value('ticketSlaFirstResponseMinutes')) && !Number(value('ticketSlaResolutionHours'));
  form.querySelector('[data-out-of-hours]').hidden = !openDays().length;
  const reply = form.querySelector('[data-auto-reply]');
  const toggle = reply.querySelector('.toggle');
  toggle.disabled = !hasKey();
  // The bot turns it off with the key.
  if (toggle.disabled) toggle.checked = false;
  reply.querySelector('.settings-row__description').textContent = toggle.disabled ? texts.autoNeedsKey : texts.autoReply;
}

/** The kinds the web form offers, as they are written now. */
function drawWebKinds() {
  const list = form.querySelector('[data-web-types]');
  const rows = kindRows();
  const template = form.querySelector('template[data-web-type]').content;
  while (list.children.length > rows.length) list.lastElementChild.remove();
  while (list.children.length < rows.length) list.append(template.firstElementChild.cloneNode(true));
  rows.forEach((row, at) => {
    const line = list.children[at];
    const label = fieldOf(row, 'label').value;
    // Kept for some roles, it is never offered to a visitor nobody knows.
    const isKept = fieldOf(row, 'openerRoleIds').selectedOptions.length > 0;
    line.querySelector('.settings-row__label').textContent = label;
    const description = line.querySelector('.settings-row__description');
    description.textContent = isKept ? texts.webRestricted : '';
    description.hidden = !isKept;
    const toggle = line.querySelector('.toggle');
    toggle.setAttribute('aria-label', label);
    toggle.disabled = isKept;
    toggle.checked = !isKept && fieldOf(row, 'webEnabled').checked;
  });
}

function drawAll() {
  kindRows().forEach(drawKind);
  kindRows().forEach(drawConditions);
  drawDependents();
  drawWebKinds();
  drawBadges();
  drawStatus();
  drawPreviews();
}

/** Sets a field as a member would, so that what shows it follows. */
function put(field, wanted) {
  if (field.type === 'select-multiple') for (const option of field.options) option.selected = wanted.includes(option.value);
  else if (field.type === 'checkbox') field.checked = wanted;
  else field.value = wanted;
  field.dispatchEvent(new Event('change', { bubbles: true }));
}

function read(field) {
  if (field.type === 'select-multiple') return [...field.selectedOptions].map((option) => option.value);
  return field.type === 'checkbox' ? field.checked : field.value;
}

/** Opens the editor of `row` on its first tab. */
function openEditor(row) {
  const dialog = row.querySelector('dialog');
  showTab(dialog, 'general');
  dialog.showModal();
}

function showTab(dialog, tab) {
  for (const radio of dialog.querySelectorAll('.segmented__input')) radio.checked = radio.value === tab;
  for (const pane of dialog.querySelectorAll('[data-pane]')) pane.hidden = pane.dataset.pane !== tab;
}

// A kind made for the occasion: cancelling forgets it.
const fresh = new WeakSet();
const snapshots = new WeakMap();
let isQuiet = false;

function addKind({ quiet }) {
  isQuiet = quiet;
  kinds.querySelector(':scope > li > [data-adds]').click();
}

/** Never without a kind: the panel needs one button. */
function keepOne() {
  if (!kindRows().length) addKind({ quiet: true });
}

/** A line the server drew: it is an edit, and what it needs first is at hand. */
function welcomeLine(line) {
  if (line.hasAttribute('data-new')) {
    line.removeAttribute('data-new');
    if (!isQuiet) {
      fresh.add(line);
      openEditor(line);
    }
    isQuiet = false;
  } else if (line.matches('.tkc-question, .tkc-profile')) {
    line.querySelector('input:not([type="hidden"])').focus();
  }
  form.dispatchEvent(new Event('input', { bubbles: true }));
}

/** `cloneNode` forgets what is picked in the lists. */
function copied(question) {
  const copy = question.cloneNode(true);
  const lists = question.querySelectorAll('select');
  copy.querySelectorAll('select').forEach((select, at) => { select.value = lists[at].value; });
  return copy;
}

function snapshot(row) {
  return {
    values: fieldsOf(row).map((field) => [field, read(field)]),
    questions: questionsOf(row).map(copied),
  };
}

function restore(row, { values, questions }) {
  for (const [field, wanted] of values) put(field, wanted);
  row.querySelector('.tkc-question-list').replaceChildren(...questions);
  row.dispatchEvent(new Event('kotbo:filled', { bubbles: true }));
  form.dispatchEvent(new Event('input', { bubbles: true }));
}

function pressInKinds(event) {
  const row = event.target.closest('[data-kind]');
  if (!row) return;
  const opener = event.target.closest('[data-opens]');
  if (opener && opener.closest('dialog') === null) {
    // `modal.js` opens it; here, only from its first tab and with a way back.
    showTab(row.querySelector('dialog'), 'general');
    if (!fresh.has(row)) snapshots.set(row, snapshot(row));
  } else if (event.target.closest('[data-cancels-kind]')) {
    const dialog = row.querySelector('dialog');
    if (fresh.has(row)) {
      row.remove();
      keepOne();
      kinds.dispatchEvent(new Event('input', { bubbles: true }));
    } else if (snapshots.has(row)) {
      restore(row, snapshots.get(row));
    }
    dialog.close();
  }
}
// Closed by its cross, Escape or « Done »: its edits wait for the page to be saved.
document.addEventListener('close', ({ target }) => {
  const row = target.closest?.('[data-kind]');
  if (row) fresh.delete(row);
}, true);

// ─── The rest of the form ───────────────────────────────────────────────────
function edited({ target }) {
  const web = target.closest('[data-web-types] > *');
  if (web) fieldOf(kindRows()[[...web.parentElement.children].indexOf(web)], 'webEnabled').checked = target.checked;
  // A time taken away leaves the one there was: a day is closed by its switch.
  if (target.type === 'time' && target.value) target.dataset.last = target.value;
  if (target.matches('[data-avatar]')) {
    const avatar = target.closest('.tkc-profile').querySelector('.tkc-profile__avatar');
    avatar.replaceChildren(...(isAddress(target.value) ? [Object.assign(document.createElement('img'), { src: target.value.trim(), alt: '' })] : []));
  }
  drawAll();
}

function picked({ target }) {
  if (target.type === 'time' && !target.value) target.value = target.dataset.last ?? target.defaultValue;
  // Another question, another answer.
  if (target.name?.endsWith('_showIfField')) inQuestion(target.closest('.tkc-question'), 'showIfValue').value = '';
  if (target.matches('.tkc-editor .segmented__input')) showTab(target.closest('dialog'), target.value);
  // A reference picked again: the warning was of the one saved.
  if (target.localName === 'select') target.closest('.settings-row__control, .field')?.querySelector('[data-missing]')?.setAttribute('hidden', '');
  drawAll();
}

// Discord refuses a question without a title: before htmx sends it.
document.addEventListener('submit', (event) => {
  if (event.target !== form) return;
  for (const row of kindRows()) {
    if (!fieldOf(row, 'formEnabled').checked) continue;
    const at = questionsOf(row).findIndex((question) => !question.querySelector('[data-question-label]').value.trim());
    if (at < 0) continue;
    event.preventDefault();
    event.stopPropagation();
    notices.error(fill(texts.emptyQuestion, { index: at + 1, type: fieldOf(row, 'label').value }));
    return;
  }
}, true);

/** Fills the fields of the panel; nothing is saved yet. */
function startPanel(event) {
  const template = event.target.closest('[data-panel-template]')?.dataset;
  if (!template) return;
  for (const [name, wanted] of [['Title', template.title], ['Desc', template.description], ['ButtonText', template.button], ['Color', template.colour]]) put(form.elements.namedItem(`ticketEmbed${name}`), wanted);
}

// The panel is sent from what is saved: the page is only saved first with edits.
document.addEventListener('htmx:configRequest', ({ target, detail }) => {
  if (target === form && detail.path.endsWith('/config/panel') && !isEdited(form)) detail.parameters.unchanged = 'on';
});

/** The page as it opens, or as the server drew it again. */
function dress() {
  root = document.getElementById('ticket-settings');
  form = document.getElementById('ticket-config');
  layout = root.querySelector('.tkc-layout');
  kinds = form.querySelector('[data-kinds]');
  texts = JSON.parse(root.dataset.texts);
  root.addEventListener('click', browse);
  root.addEventListener('click', startPanel);
  form.addEventListener('input', edited);
  form.addEventListener('change', picked);
  kinds.addEventListener('click', pressInKinds);
  // A kind removed by `repeated_rows.js`.
  kinds.addEventListener('input', ({ target }) => {
    if (target === kinds) keepOne();
  });
  form.querySelector('[data-adds-kind]').addEventListener('click', () => addKind({ quiet: false }));
  form.querySelector('[data-sheet-title]').textContent = labelOf(form.querySelector('[data-section]:not([hidden])')?.dataset.section);
  drawAll();
}

if (document.getElementById('ticket-settings')) dress();
// After the shared options and the searches, which listen on the document too.
document.addEventListener('kotbo:added', ({ target }) => {
  if (target.querySelector('#ticket-settings')) dress();
  else if (form?.contains(target) && target.matches('[data-row]')) welcomeLine(target);
  else if (target.id === 'ticket-ai-key') drawAll();
});
