// The settings of the tickets (`components/tickets/settings.html`): one section at a
// time, what a member still lacks to open a ticket, the kinds of tickets edited in
// their window, and the messages as Discord will show them. The bot puts back its
// usual value for each field it isn't sent: every field is sent, shown or not.
import { markSaved } from 'kotbo/actions';
import { markdownOf } from 'kotbo/markdown';
import { notices } from 'kotbo/notices';

const root = document.getElementById('ticket-settings');
const form = document.getElementById('ticket-config');
const layout = root.querySelector('.tkc-layout');
const kinds = form.querySelector('[data-kinds]');
const texts = JSON.parse(root.dataset.texts);

const fill = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => (key in values ? values[key] : whole));
const newId = () => crypto.randomUUID();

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

root.addEventListener('click', (event) => {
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
});
form.querySelector('[data-sheet-title]').textContent = labelOf(form.querySelector('[data-section]:not([hidden])')?.dataset.section);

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

function drawPreviews() {
  drawPreview(form.querySelector('[data-preview="panel"]'), {
    title: value('ticketEmbedTitle') || texts.embedTitle,
    body: value('ticketEmbedDesc') || texts.embedDesc,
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
const itemOf = (row) => row.querySelector('[data-item="ticketTypes"]');
const isQuestionPart = (element) => Boolean(element.closest('[data-item="formCustomFields"]'));
/** The fields of the kind itself, its questions left out. */
const fieldsOf = (row) => [...itemOf(row).querySelectorAll('input, select, textarea')].filter((field) => field.name && !isQuestionPart(field) && !('unsent' in field.dataset));
const fieldOf = (row, name) => fieldsOf(row).find((field) => field.name === name);
const questionsOf = (row) => [...row.querySelectorAll('.tkc-question-list > [data-row]')];
const keyOf = (row) => row.querySelector('dialog').id.replace(/-editor$/, '');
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
  row.querySelector('[data-sends-panel]').dataset.body = JSON.stringify({ typeId: fieldOf(row, 'id').value });
  drawPreview(row.querySelector('[data-preview="kind"]'), welcome(row));
}

function drawAll() {
  kindRows().forEach(drawKind);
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
  isQuiet = false;
  return kindRows().at(-1);
}

/** Never without a kind: the panel needs one button. */
function keepOne() {
  if (!kindRows().length) addKind({ quiet: true });
}

// After the shared options and the searches, which listen on the document too.
document.addEventListener('kotbo:added', ({ target }) => {
  if (!kinds.contains(target)) return;
  if (target.matches('[data-kind]')) {
    const dialog = target.querySelector('dialog');
    for (const opener of target.querySelectorAll('[data-opens]')) opener.dataset.opens = dialog.id;
    put(fieldOf(target, 'id'), newId());
    put(fieldOf(target, 'label'), fill(texts.typeLabel, { index: kindRows().length }));
    put(fieldOf(target, 'categoryId'), value('ticketCategoryId'));
    target.dispatchEvent(new Event('kotbo:filled', { bubbles: true }));
    if (!isQuiet) {
      fresh.add(target);
      openEditor(target);
    }
  } else if (target.matches('.tkc-question')) {
    const list = target.parentElement;
    put(target.querySelector('[name="id"]'), `field_${Math.random().toString(36).slice(2, 10)}`);
    put(target.querySelector('[name="label"]'), fill(texts.questionLabel, { index: [...list.children].filter((child) => child.matches('[data-row]')).length }));
  }
  drawAll();
});

function duplicate(row) {
  const copy = addKind({ quiet: true });
  const from = fieldsOf(row);
  const to = fieldsOf(copy);
  from.forEach((field, at) => to[at] && to[at].name === field.name && put(to[at], read(field)));
  put(fieldOf(copy, 'id'), newId());
  put(fieldOf(copy, 'label'), `${fieldOf(row, 'label').value} ${texts.copySuffix}`.trim().slice(0, 80));
  const [oldKey, newKey] = [keyOf(row), keyOf(copy)];
  const end = copy.querySelector('.tkc-question-list > template');
  for (const question of questionsOf(row)) {
    const clone = question.cloneNode(true);
    for (const element of [clone, ...clone.querySelectorAll('[id], [for]')]) {
      for (const name of ['id', 'for']) {
        const old = element.getAttribute(name);
        if (old?.startsWith(`${oldKey}-`)) element.setAttribute(name, `${newKey}-${old.slice(oldKey.length + 1)}`);
      }
    }
    end.before(clone);
  }
  row.after(copy);
  copy.dispatchEvent(new Event('kotbo:filled', { bubbles: true }));
  kinds.dispatchEvent(new Event('input', { bubbles: true }));
}

function snapshot(row) {
  return {
    values: fieldsOf(row).map((field) => [field, read(field)]),
    questions: questionsOf(row).map((question) => question.cloneNode(true)),
  };
}

function restore(row, { values, questions }) {
  for (const [field, wanted] of values) put(field, wanted);
  const end = row.querySelector('.tkc-question-list > template');
  for (const question of questionsOf(row)) question.remove();
  for (const question of questions) end.before(question);
  row.dispatchEvent(new Event('kotbo:filled', { bubbles: true }));
  form.dispatchEvent(new Event('input'));
}

kinds.addEventListener('click', (event) => {
  const row = event.target.closest('[data-kind]');
  if (!row) return;
  const opener = event.target.closest('[data-opens]');
  if (opener && opener.closest('dialog') === null) {
    // `modal.js` opens it; here, only from its first tab and with a way back.
    showTab(row.querySelector('dialog'), 'general');
    if (!fresh.has(row)) snapshots.set(row, snapshot(row));
  } else if (event.target.closest('[data-duplicates]')) {
    duplicate(row);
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
});
// Closed by its cross, Escape or « Done »: its edits wait for the page to be saved.
document.addEventListener('close', ({ target }) => {
  const row = target.closest?.('[data-kind]');
  if (row) fresh.delete(row);
}, true);
kinds.addEventListener('change', ({ target }) => {
  if (target.matches('.tkc-editor .segmented__input')) showTab(target.closest('dialog'), target.value);
});
// A kind removed by `repeated_rows.js`.
kinds.addEventListener('input', ({ target }) => {
  if (target === kinds) keepOne();
});
form.querySelector('[data-adds-kind]').addEventListener('click', () => addKind({ quiet: false }));

// ─── The rest of the form ───────────────────────────────────────────────────
document.addEventListener('kotbo:added', ({ target }) => {
  if (target.matches('.tkc-profile')) put(target.querySelector('[name="id"]'), newId().slice(0, 12));
});
form.addEventListener('input', ({ target }) => {
  if (target.name === 'avatarUrl' && target.closest('.tkc-profile')) {
    const avatar = target.closest('.tkc-profile').querySelector('.tkc-profile__avatar');
    avatar.replaceChildren(...(isAddress(target.value) ? [Object.assign(document.createElement('img'), { src: target.value.trim(), alt: '' })] : []));
  }
  drawAll();
});
form.addEventListener('change', ({ target }) => {
  // A reference picked again: the warning was of the one saved.
  if (target.localName === 'select') target.closest('.settings-row__control, .field')?.querySelector('[data-missing]')?.setAttribute('hidden', '');
  drawAll();
});

// Discord refuses a question without a title: before it goes out.
form.addEventListener('submit', (event) => {
  for (const row of kindRows()) {
    if (!fieldOf(row, 'formEnabled').checked) continue;
    const at = questionsOf(row).findIndex((question) => !question.querySelector('[name="label"]').value.trim());
    if (at < 0) continue;
    event.preventDefault();
    event.stopPropagation();
    notices.error(fill(texts.emptyQuestion, { index: at + 1, type: fieldOf(row, 'label').value }));
    return;
  }
});

const isChoice = (style) => style === 'SELECT' || style === 'RADIO';
const choicesOf = (text) => (text ?? '').split(',').map((choice) => choice.trim()).filter(Boolean);
const trimmedOrNull = (text) => (typeof text === 'string' ? text.trim() || null : text ?? null);

form.addEventListener('kotbo:write', ({ detail }) => {
  detail.bodies = detail.bodies.map((body) => ({
    ...body,
    ticketRecordingNoticeText: trimmedOrNull(body.ticketRecordingNoticeText),
    ticketInboundEmailAddress: trimmedOrNull(body.ticketInboundEmailAddress),
    ticketInboundEmailSecret: trimmedOrNull(body.ticketInboundEmailSecret),
    ticketReplyProfiles: (body.ticketReplyProfiles ?? []).filter(({ name }) => name.trim()),
    ticketTypes: (body.ticketTypes ?? []).map(({ formCustomFields = [], ...kind }) => ({
      ...kind,
      // The first role copied: the screens that read only one stay right.
      staffRoleId: kind.staffRoleIds[0] ?? '',
      formCustomFields: formCustomFields.map(({ id, label, placeholder, style, required, choicesString }) => ({
        id,
        label: label.trim(),
        placeholder: placeholder.trim(),
        style,
        required: required !== false,
        choices: isChoice(style) ? choicesOf(choicesString) : [],
      })),
    })),
  }));
});

// What the automatic setup made on the server, before reading it again.
root.querySelector('[data-sets-up]').addEventListener('kotbo:written', (event) => {
  event.preventDefault();
  const made = (event.detail.answer?.items ?? []).filter(({ created }) => created).map(({ name }) => `#${name}`);
  notices.success(made.length ? fill(texts.setupCreated, { names: made.join(', ') }) : texts.setupNothing);
  location.reload();
});

// A kind saved without an id: it gets one, as the page opened with it.
let gotIds = false;
for (const row of kindRows()) {
  const id = fieldOf(row, 'id');
  if (!id.value) {
    id.value = newId();
    gotIds = true;
  }
}
drawAll();
if (gotIds) markSaved(form);
