// The settings of the tickets (`components/tickets/settings.html`): one section at a
// time, what a member still lacks to open a ticket, the kinds of tickets edited in
// their window, and the messages as Discord will show them. The usual value is put
// back for each field that isn't sent: every field is sent, shown or not. The server
// draws the lines added, and all of it once it is saved.
import { isEdited } from 'kotbo/actions';
import { notices } from 'kotbo/notices';
import { addKind, keepOne, pressInKinds, put, showTab, welcomeLine } from './ticket_settings/kind_editor.js';
import { drawConditions, drawKind, inQuestion } from './ticket_settings/kinds.js';
import { drawPreviews, isAddress } from './ticket_settings/previews.js';
import { browse, labelOf } from './ticket_settings/sections.js';
import { fieldOf, fill, form, kindRows, kinds, questionsOf, root, takePage, texts } from './ticket_settings/shown.js';
import { drawBadges, drawDependents, drawStatus, drawWebKinds } from './ticket_settings/summary.js';
import { fillFromStaff, startSlot } from './ticket_settings/support_hours.js';

function drawAll() {
  kindRows().forEach(drawKind);
  kindRows().forEach(drawConditions);
  drawDependents();
  drawWebKinds();
  drawBadges();
  drawStatus();
  drawPreviews();
}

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
  takePage();
  root.addEventListener('click', browse);
  root.addEventListener('click', startPanel);
  root.addEventListener('click', fillFromStaff);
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
  else if (form?.contains(target) && target.matches('[data-row]')) {
    if (target.matches('[data-hours-slot]')) startSlot(target);
    welcomeLine(target);
  }
});
