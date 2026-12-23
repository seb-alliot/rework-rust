// The people the cell follows, one page each: their notes, then their cases,
// which open in place. The bot writes down who opens a file of notes, so it is
// asked one person at a time. A note says when it is erased, and is kept longer
// for a reason.
import { asks, notices } from 'kotbo/notices';
import { send } from 'kotbo/send';
import { cases } from './case_list.js';
import { askToSignIn, keepsHidden, leave, open as openCase, openedCase, pane } from './open_case.js';
import { shownTab } from './shown_tab.js';

const people = document.getElementById('wb-people');
const list = document.getElementById('wb-people-list');
const file = document.getElementById('wb-person');
const shown = file.querySelector('[data-when="open"]');
const both = document.getElementById('wb-cases');
const search = document.getElementById('wb-profile-search');
const tagKept = people.querySelector('[data-people-tag]');
const text = people.dataset;
const api = `${document.getElementById('wb-list').dataset.api}/profiles`;

let subject = null;
let isBusy = false;
/** The sensitive notes the member asked to see, while the file stays open. */
const revealed = new Set();

const persons = () => [...list.querySelectorAll('[data-person]')];
const personOf = (id) => persons().find((person) => person.dataset.person === id);
const profile = () => shown.querySelector('[data-profile]');
const show = (state) => {
  for (const part of file.querySelectorAll(':scope > [data-when]')) part.hidden = part.dataset.when !== state;
};
const tellWhy = (error) => notices.error((typeof error.reason === 'string' && error.reason) || text.updateFailed);

/** The people the search and the tag keep. */
function keep() {
  const needle = search.value.trim().toLowerCase();
  const tag = tagKept?.value;
  for (const person of persons()) {
    const isKept = person.querySelector('[data-person-name]').textContent.toLowerCase().includes(needle) && (!tag || person.dataset.tags.split(' ').includes(tag));
    person.parentElement.hidden = !isKept;
  }
}

function mark() {
  for (const person of persons()) {
    if (person.dataset.person === subject) person.setAttribute('aria-current', 'true');
    else person.removeAttribute('aria-current');
  }
}

/** The case file goes back beside the list of the cases. */
function sendFileBack() {
  if (pane.parentElement !== both) both.append(pane);
}

/** The cases about the person, from the list the page already has; the one opened shows its file under its line. */
function drawCases(isOnProfiles = shownTab() === 'profiles') {
  const about = profile()?.querySelector('[data-person-cases]');
  if (!about) return;
  const theirs = cases().filter((row) => row.dataset.subject === subject);
  const around = about.closest('.wb-person-cases');
  around.querySelector('[data-person-cases-title]').textContent = around.dataset.casesTitle.replace('{count}', theirs.length);
  around.querySelector('[data-no-case]').hidden = theirs.length > 0;
  sendFileBack();
  about.replaceChildren(...theirs.map((row) => {
    const line = people.querySelector('template[data-person-case]').content.firstElementChild.cloneNode(true);
    const button = line.firstElementChild;
    const isOpened = row.dataset.case === openedCase();
    button.dataset.personCase = row.dataset.case;
    button.setAttribute('aria-expanded', String(isOpened));
    button.querySelector('strong').textContent = row.querySelector('.wb-case__title').textContent;
    button.querySelector('[data-marks]').append(row.querySelector('.wb-case__marks .badge').cloneNode(true), row.querySelector('[data-status-badge] .badge').cloneNode(true));
    if (isOpened && isOnProfiles) line.append(pane);
    return line;
  }));
}

/** The notes show unless the page is kept discreet; a sensitive one waits for a click more. */
function hold() {
  const held = profile()?.querySelector('[data-held]');
  if (!held) return;
  const isHidden = keepsHidden();
  held.querySelector('[data-kept-hidden]').hidden = !isHidden;
  held.querySelector('[data-content]')?.remove();
  if (isHidden) return;
  const content = document.createElement('div');
  content.dataset.content = '';
  content.className = 'stack';
  content.append(held.querySelector('template').content.cloneNode(true));
  held.append(content);
  for (const note of content.querySelectorAll('[data-profile-note]')) {
    if (revealed.has(note.dataset.profileNote)) reveal(note);
  }
}

function reveal(note) {
  const kept = note.querySelector('template[data-sensitive]');
  if (!kept) return;
  revealed.add(note.dataset.profileNote);
  note.querySelector('[data-does="note-reveal"]').replaceWith(kept.content.cloneNode(true));
  kept.remove();
}

/** The line of the person says what their file holds now; a first note gives them a line. */
function tell() {
  const read = profile();
  if (!read || !('kept' in read.dataset)) return;
  let person = personOf(subject);
  if (!person) {
    const line = people.querySelector('template[data-person-new-line]').content.firstElementChild.cloneNode(true);
    person = line.firstElementChild;
    person.dataset.person = subject;
    person.querySelector('[data-person-name]').textContent = read.dataset.name;
    list.prepend(line);
    people.querySelector('[data-people-tools]').hidden = false;
    people.querySelector('[data-people-title]').textContent = text.title.replace('{count}', persons().length);
  }
  person.querySelector('[data-person-notes]').textContent = read.dataset.notes;
  const expiry = person.querySelector('[data-person-expiry]');
  expiry.hidden = !read.dataset.expiry;
  expiry.lastElementChild.textContent = read.dataset.expiry;
  const picked = [...read.querySelectorAll('[data-profile-tag][aria-pressed="true"]')];
  person.dataset.tags = picked.map((tag) => tag.dataset.profileTag).join(' ');
  person.querySelector('[data-person-tags]').replaceChildren(...picked.map((tag) => Object.assign(document.createElement('span'), { className: 'wb-tag', textContent: tag.textContent })));
  mark();
  keep();
}

/** Asks the server for the file, which asks the bot: the opening is written down. */
async function read(id) {
  let answer;
  try {
    const response = await fetch(`${location.pathname}?${new URLSearchParams({ part: 'profile', subject: id })}`);
    answer = response.ok && await response.text();
  } catch { /* Said below. */ }
  if (subject !== id) return;
  const fresh = document.createElement('template');
  // Written by the page's own server.
  if (answer) fresh.innerHTML = answer;
  if (fresh.content.querySelector('[data-sign-in-again]')) {
    // The cases say how to sign in again.
    sendFileBack();
    shown.replaceChildren();
    show('none');
    document.getElementById('tab-cases').click();
    return void askToSignIn();
  }
  const read = fresh.content.querySelector('[data-profile]');
  if (!read) {
    show('none');
    return void notices.error(text.loadFailed);
  }
  sendFileBack();
  shown.replaceChildren(read);
  show('open');
  hold();
  drawCases();
  tell();
}

function open(id) {
  if (id !== subject) revealed.clear();
  subject = id;
  sendFileBack();
  shown.replaceChildren();
  mark();
  show('waits');
  read(id);
}

/** One write at a time in the file, read again after it; a refusal is said with the bot's words. */
async function write(work) {
  if (isBusy || !profile()) return;
  const id = subject;
  isBusy = true;
  try {
    await work(`${api}/${encodeURIComponent(id)}`);
  } catch (error) {
    isBusy = false;
    return void tellWhy(error);
  }
  isBusy = false;
  await read(id);
}

/** The form to find a member of the server, to start their file. */
function pickSomeone(isPicking) {
  people.querySelector('[data-person-picked]').hidden = !isPicking;
  people.querySelector('[data-does="person-new"]').hidden = isPicking;
  people.querySelector('[data-does="person-new-leave"]').hidden = !isPicking;
  if (isPicking) document.getElementById('wb-profile-pick').focus();
}

/** The form that says why a note is kept longer, or its buttons. */
function extend(note, isExtended) {
  note.querySelector('[data-note-extended]').hidden = !isExtended;
  note.querySelector('[data-note-tools]').hidden = isExtended;
  if (isExtended) note.querySelector('[data-note-extended] input').focus();
  else note.querySelector('[data-note-extended]').reset();
}

const noteOf = (within) => within.closest('[data-profile-note]');
const STEPS = {
  'person-new': () => pickSomeone(true),
  'person-new-leave': () => pickSomeone(false),
  'note-reveal': (button) => reveal(noteOf(button)),
  'note-extend': (button) => extend(noteOf(button), true),
  'note-extend-leave': (button) => extend(noteOf(button), false),
  async 'note-delete'(button) {
    const note = noteOf(button).dataset.profileNote;
    if (!await asks(text.deletes, { confirmLabel: text.deletesLabel, tone: 'danger' })) return;
    write((address) => send('DELETE', `${address}/notes/${encodeURIComponent(note)}`));
  },
};

people.addEventListener('click', ({ target }) => {
  // A button of the case file opened under its line is the case's own.
  if (target.closest('#wb-file')) return;
  const step = target.closest('[data-does]');
  if (step) return void STEPS[step.dataset.does]?.(step);
  const person = target.closest('[data-person]');
  if (person) return void open(person.dataset.person);
  const tag = target.closest('[data-profile-tag]');
  if (tag) {
    const put = [...shown.querySelectorAll('[data-profile-tag][aria-pressed="true"]')].map((each) => each.dataset.profileTag);
    const tagIds = put.includes(tag.dataset.profileTag) ? put.filter((id) => id !== tag.dataset.profileTag) : [...put, tag.dataset.profileTag];
    return void write((address) => send('PUT', `${address}/tags`, { tagIds }));
  }
  const about = target.closest('[data-person-case]');
  if (!about) return;
  // Opening a case is written down; closing its line leaves it.
  if (about.dataset.personCase === openedCase()) leave();
  else openCase(about.dataset.personCase);
});

people.addEventListener('submit', (event) => {
  const form = event.target;
  if (form.closest('#wb-file')) return;
  event.preventDefault();
  if ('noteExtended' in form.dataset) {
    const reason = form.elements.reason.value.trim();
    const note = noteOf(form).dataset.profileNote;
    if (reason) write((address) => send('POST', `${address}/notes/${encodeURIComponent(note)}/extend`, { reason }));
  } else if ('profileNoteNew' in form.dataset) {
    const content = form.elements.content.value.trim();
    const sensitive = form.elements.sensitive.checked;
    if (!content) return;
    write(async (address) => {
      const { note } = await send('POST', `${address}/notes`, { content, subjectName: profile().dataset.name, sensitive });
      // Who just wrote a sensitive note still reads it.
      if (sensitive && note?.id) revealed.add(note.id);
    });
  }
});

people.addEventListener('change', ({ target }) => {
  if (!target.matches('[data-note-template]')) return;
  // Added to what is written already, which stays.
  const note = target.form.elements.content;
  if (target.value) note.value = note.value.trim() ? `${note.value.trimEnd()}\n\n${target.value}` : target.value;
  target.value = '';
});

people.addEventListener('kotbo:picked', ({ detail }) => {
  pickSomeone(false);
  if (detail?.id) open(detail.id);
});
search.addEventListener('input', keep);
tagKept?.addEventListener('change', keep);

// The line of a case follows the case opened, and its file goes back to the
// cases when their tab is shown.
pane.addEventListener('wb:case-picked', () => drawCases());
pane.addEventListener('wb:discretion', hold);
document.addEventListener('click', ({ target }) => {
  const tab = target.closest('#wb [role="tab"], [data-shows-tab]');
  if (!tab || tab.closest('#wb-file')) return;
  if ((tab.dataset.showsTab ?? tab.id.slice('tab-'.length)) === 'profiles') drawCases(true);
  else sendFileBack();
});

// A link leads to someone's file, read once: loading the page again doesn't
// come back to it.
if (new URLSearchParams(location.search).has('profile')) history.replaceState(history.state, '', location.pathname);
if (text.asked) open(text.asked);
