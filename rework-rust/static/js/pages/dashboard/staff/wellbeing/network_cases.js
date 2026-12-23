// `components/wellbeing/network_cases.html`: the cases of the network entrusted
// to the member. One opens at a time, read from the bot which writes the
// opening down in the journal of the cell it comes from.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { keepsHidden, pane } from './open_case.js';

const entrusted = document.getElementById('wb-network-cases');
const { api, about, failed, noteSaved } = entrusted.dataset;
const held = entrusted.querySelector('template');

let opened = null;
let isReading = false;
let isSending = false;

const made = (tag, className, text = '') => Object.assign(document.createElement(tag), { className, textContent: text });
const tellWhy = (error) => notices.error((typeof error.reason === 'string' && error.reason) || failed);
const when = (iso) => new Date(iso).toLocaleString(document.documentElement.lang || undefined);

function noteOf({ authorName, content, createdAt }) {
  const note = made('li', '');
  note.append(made('small', '', `${authorName} · ${when(createdAt)}`), made('p', 'wb-entrusted__text', content));
  return note;
}

/** What members wrote stays out of sight while the page is kept discreet. */
function hold() {
  if (!opened) return;
  const isHidden = keepsHidden();
  opened.querySelector('[data-when-hidden]').hidden = !isHidden;
  opened.querySelector('[data-when-shown]').hidden = isHidden;
}

function close() {
  opened?.previousElementSibling.setAttribute('aria-expanded', 'false');
  opened?.remove();
  opened = null;
}

function show(head, item) {
  close();
  opened = held.content.firstElementChild.cloneNode(true);
  opened.dataset.case = item.id;
  opened.querySelector('[data-about]').textContent = about.replace('{name}', item.subjectName);
  opened.querySelector('[data-summary]').textContent = item.summary;
  const notes = opened.querySelector('[data-notes]');
  notes.append(...item.notes.map(noteOf));
  notes.hidden = !item.notes.length;
  head.setAttribute('aria-expanded', 'true');
  head.after(opened);
  hold();
}

async function open(head) {
  if (isReading) return;
  if (opened?.dataset.case === head.dataset.entrusted) return close();
  isReading = true;
  head.setAttribute('aria-busy', 'true');
  try {
    const response = await fetch(`${api}/${encodeURIComponent(head.dataset.entrusted)}`);
    const answer = await response.json().catch(() => ({}));
    if (!response.ok) throw Object.assign(new Error(), { reason: answer.error });
    show(head, answer.item);
  } catch (error) {
    tellWhy(error);
  } finally {
    isReading = false;
    head.removeAttribute('aria-busy');
  }
}

async function addNote(form) {
  const field = form.elements.content;
  const content = field.value.trim();
  if (!content || isSending) return;
  isSending = true;
  const sends = form.querySelector('button');
  sends.disabled = true;
  try {
    const { note } = await send('POST', `${api}/${encodeURIComponent(opened.dataset.case)}/notes`, { content });
    const notes = opened.querySelector('[data-notes]');
    notes.append(noteOf(note));
    notes.hidden = false;
    field.value = '';
    notices.success(noteSaved);
  } catch (error) {
    tellWhy(error);
  } finally {
    isSending = false;
    sends.disabled = !field.value.trim();
  }
}

entrusted.addEventListener('click', ({ target }) => {
  const head = target.closest('[data-entrusted]');
  if (head) open(head);
});
entrusted.addEventListener('input', ({ target }) => {
  if (target.name === 'content') target.form.querySelector('button').disabled = !target.value.trim();
});
entrusted.addEventListener('submit', (event) => {
  event.preventDefault();
  addNote(event.target);
});
pane.addEventListener('wb:discretion', hold);
