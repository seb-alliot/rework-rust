// The dialog of a menu of roles: its buttons in the order of the message, what
// Discord will show of it, and what is sent to the bot. The rules are the bot's
// (`packages/contracts/src/types/reactionRoles.ts`).
import { asks } from 'kotbo/notices';
import { markdownOf } from 'kotbo/markdown';

let form;
let dialog;
let list;
let texts;
let known;
let longestLabel;
/** The menu as the dialog was opened with it. */
let opened;
const IN_A_ROW = 5;
const USUAL_COLOR = '#5865F2';

const rows = () => [...list.children].filter((child) => child.matches('[data-row]'));
const find = (wanted) => dialog.querySelector(wanted);

/** A field of a row, whose name ends with `part`. */
const fieldOf = (row, part) => row.querySelector(`[name$="_${part}"]`);

/** Says `text` where the form speaks; nothing, to empty it. */
const tell = (text = '') => form.dispatchEvent(new CustomEvent('kotbo:feedback', { bubbles: true, detail: { text, tone: 'error' } }));

/** The menu as it is written. */
function menuOf() {
  const { title, description, showCounts, embedColor, channelId, buttonMode } = form.elements;
  return {
    title: title.value,
    description: description.value,
    showCounts: showCounts.checked,
    embedColor: embedColor.value,
    channelId: channelId.value,
    buttonMode: buttonMode.value,
    options: rows().map((row) => ({
      emoji: fieldOf(row, 'emoji').value,
      label: fieldOf(row, 'label').value,
      roleId: fieldOf(row, 'roleId').value,
      newRole: JSON.parse(fieldOf(row, 'newRole')?.value ?? 'null'),
      style: row.querySelector('[name$="_style"]:checked').value,
      mode: row.querySelector('[name$="_mode"]:checked').value,
    })),
  };
}

// ── The rules ───────────────────────────────────────────────────────────────
const secondClick = (own, menu) => (menu === 'exclusive' ? 'toggle' : own || menu);

function usualText(mode, buttons) {
  if (mode === 'exclusive') return texts.usualExclusive;
  const clicks = new Set(buttons.map((button) => secondClick(button.mode, mode)));
  if (clicks.size > 1) return texts.usualMixed;
  return clicks.has('add_only') ? texts.usualAddOnly : texts.usual;
}

function blockerOf(roleId) {
  const { roles, access } = known;
  if (!roleId || !access || !Object.keys(roles).length) return '';
  if (!roles[roleId]) return texts.blockedMissing;
  if (!access.canManageRoles) return texts.blockedNoPermission;
  return roles[roleId].position >= access.topPosition ? texts.blockedTooHigh : '';
}

const roleName = (button) => (button.roleId ? known.roles[button.roleId]?.name ?? '' : button.newRole?.name ?? '');
/** The text published on a button: the one written, or the name of its role. */
const labelOf = (button) => (button.label.trim() || roleName(button)).slice(0, longestLabel);

function labelWithCount(label, count) {
  const counted = ` · ${count}`;
  return label.slice(0, longestLabel - counted.length) + counted;
}

// ── What is shown ───────────────────────────────────────────────────────────
function drawPreview(menu) {
  const embed = find('[data-preview]');
  embed.style.setProperty('--embed-color', menu.embedColor || USUAL_COLOR);
  embed.querySelector('h3').replaceChildren(markdownOf(menu.title || texts.titleNone));
  embed.querySelector('div').replaceChildren(markdownOf(menu.description.trim() || usualText(menu.buttonMode, menu.options)));
  const lines = [];
  menu.options.forEach((button, at) => {
    if (at % IN_A_ROW === 0) lines.push(Object.assign(document.createElement('div'), { className: 'discord-button-message-preview__row' }));
    const shown = Object.assign(document.createElement('span'), { className: `discord-button-message-preview__button discord-button-message-preview__button--${button.style}` });
    const label = labelOf(button);
    if (button.emoji) shown.append(...markdownOf(button.emoji).firstChild.childNodes, ' ');
    shown.append(menu.showCounts && label ? labelWithCount(label, known.counts[button.roleId] ?? 0) : label);
    lines.at(-1).append(shown);
  });
  find('[data-preview-buttons]').replaceChildren(...lines);
}

function update() {
  const menu = menuOf();
  const isExclusive = menu.buttonMode === 'exclusive';
  rows().forEach((row, at) => {
    const button = menu.options[at];
    const line = row.querySelector('[data-line]');
    // Discord starts a new row every five buttons.
    line.hidden = at === 0 || at % IN_A_ROW !== 0;
    line.textContent = line.dataset.line.replace('{n}', at / IN_A_ROW + 1);
    const grip = row.querySelector('[data-grip]');
    grip.title = grip.dataset.numberedLabel.replace('{n}', at + 1);
    grip.setAttribute('aria-label', grip.title);
    grip.setAttribute('aria-disabled', String(menu.options.length < 2));
    fieldOf(row, 'label').placeholder = roleName(button) || texts.labelNone;
    const blocker = row.querySelector('[data-blocker]');
    blocker.hidden = !blockerOf(button.roleId);
    blocker.querySelector('span').textContent = blockerOf(button.roleId);
    const cannot = row.querySelector('[data-cannot-create]');
    if (cannot) cannot.hidden = !known.access || known.access.canManageRoles;
    row.querySelector('[data-rank]').textContent = at + 1;
    row.querySelector('[data-shown-emoji]').replaceChildren(...(button.emoji ? markdownOf(button.emoji).firstChild.childNodes : []));
    row.querySelector('[data-shown-label]').textContent = labelOf(button) || texts.buttonNone;
    // A menu of one role only has no second click of its own.
    row.querySelector('[data-own-click]').hidden = isExclusive;
  });
  find('[data-exclusive-note]').hidden = !isExclusive;
  find('[data-own-options]').hidden = !(menu.showCounts || menu.embedColor || menu.options.some((button) => button.style !== 'secondary' || (button.mode && !isExclusive)));
  find('[data-text-length]').textContent = menu.description.length;
  form.elements.description.placeholder = usualText(menu.buttonMode, menu.options);
  const { savedChannel } = texts;
  find('[data-moved]').hidden = !savedChannel || !menu.channelId || menu.channelId === savedChannel;
  const created = menu.options.filter((button) => !button.roleId && button.newRole).length;
  const creates = find('[data-creates]');
  creates.hidden = created === 0;
  creates.querySelector('span').textContent = creates.dataset.creates.replace('{n}', created);
  drawPreview(menu);
}

// ── The order of the buttons ────────────────────────────────────────────────
let dragged = null;

function move(row, to) {
  const all = rows();
  const from = all.indexOf(row);
  if (to < 0 || to >= all.length || to === from) return false;
  if (to > from) all[to].after(row);
  else all[to].before(row);
  list.dispatchEvent(new Event('input', { bubbles: true }));
  return true;
}

function endDrag() {
  dragged = null;
  for (const row of rows()) row.classList.remove('is-aimed');
}

// ── Closing ─────────────────────────────────────────────────────────────────
// A menu that was changed and not published is only dropped on purpose.
const isChanged = () => JSON.stringify(menuOf()) !== opened;
async function asksToClose() {
  if (await asks(texts.discard, { confirmLabel: texts.discardLabel, tone: 'warning' })) dialog.close();
}

function isAround({ target, clientX, clientY }) {
  if (target !== dialog) return false;
  const box = dialog.getBoundingClientRect();
  return clientX < box.left || clientX > box.right || clientY < box.top || clientY > box.bottom;
}

// ── The dialog, each time the server draws one ──────────────────────────────
function connect() {
  form = document.querySelector('#rr-form');
  dialog = form.closest('dialog');
  list = form.querySelector('[data-buttons]');
  texts = form.dataset;
  known = JSON.parse(texts.known);
  longestLabel = Number(texts.longestLabel);
  dragged = null;

  form.addEventListener('input', update);
  form.addEventListener('change', update);
  find('[data-options-fold]').addEventListener('toggle', ({ target }) => form.classList.toggle('rr-form--options', target.open));

  // A role a preset proposed gives way to one of the server.
  list.addEventListener('click', ({ target }) => {
    const replaces = target.closest('[data-replaces-new-role]');
    if (!replaces) return;
    const row = replaces.closest('[data-row]');
    replaces.closest('[data-new-role]').remove();
    row.querySelector('[data-role-pick]').hidden = false;
    update();
  });
  // The emoji picked takes the place of the one written.
  list.addEventListener('click', ({ target }) => {
    const emoji = target.closest('.emoji-field__button')?.closest('[data-emoji-field]').querySelector('input');
    emoji?.setSelectionRange(0, emoji.value.length);
  }, true);

  list.addEventListener('dragstart', (event) => {
    const grip = event.target.closest?.('[data-grip]');
    if (!grip || rows().length < 2) return event.preventDefault();
    dragged = grip.closest('[data-row]');
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('text/plain', String(rows().indexOf(dragged)));
    return undefined;
  });
  list.addEventListener('dragover', (event) => {
    const over = event.target.closest('[data-row]');
    if (!dragged || !over) return;
    event.preventDefault();
    for (const row of rows()) row.classList.toggle('is-aimed', row === over && row !== dragged);
  });
  list.addEventListener('drop', (event) => {
    const over = event.target.closest('[data-row]');
    if (!dragged || !over) return;
    event.preventDefault();
    move(dragged, rows().indexOf(over));
    endDrag();
  });
  list.addEventListener('dragend', endDrag);
  // The arrows on a grip: the same move, from the keyboard.
  list.addEventListener('keydown', (event) => {
    const grip = event.target.closest('[data-grip]');
    if (!grip || !['ArrowUp', 'ArrowDown'].includes(event.key)) return;
    event.preventDefault();
    const row = grip.closest('[data-row]');
    if (move(row, rows().indexOf(row) + (event.key === 'ArrowUp' ? -1 : 1))) grip.focus();
  });

  // Heard before htmx, which sends the form.
  form.addEventListener('submit', (event) => {
    const menu = menuOf();
    const isIncomplete = menu.options.some((button) => !labelOf(button) || (!button.roleId && !button.newRole));
    const refusal = !menu.title ? form.elements.title.validationMessage : !menu.channelId ? texts.pickChannel : isIncomplete ? texts.incomplete : '';
    if (!refusal) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (menu.title) tell(refusal);
    else form.elements.title.reportValidity();
  }, { capture: true });

  dialog.addEventListener('cancel', (event) => {
    // The window of the question is another dialog; its own `cancel` doesn't bubble.
    if (!isChanged()) return;
    event.preventDefault();
    asksToClose();
  });
  dialog.addEventListener('click', (event) => {
    if (!event.target.closest('[data-closes]') && !isAround(event)) return;
    if (!isChanged()) return;
    event.stopPropagation();
    asksToClose();
  }, true);

  // What the page said before is over.
  tell(texts.refusedPreset);
  update();
  opened = JSON.stringify(menuOf());
}

function follow() {
  const drawn = document.querySelector('#rr-form');
  if (!drawn) return;
  if (drawn !== form) connect();
  // A button the server added.
  else update();
}
follow();
document.addEventListener('kotbo:added', follow);
