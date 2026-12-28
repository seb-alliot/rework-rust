// The people the cell follows, one page each: their notes, then their cases,
// which open in place. The bot writes down who opens a file of notes, so it is
// asked one person at a time. A note says when it is erased, and is kept longer
// for a reason. The forms of the file go out by htmx; it is read again after each.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { readOrNull } from 'kotbo/read';
import { cases } from './case_list.js';
import { askToSignIn, keepsHidden, leave, open as openCase, openedCase, pane } from './open_case.js';
import { shownTab } from './shown_tab.js';

onPage('#wb-people', (people, signal) => {
  const list = document.getElementById('wb-people-list');
  const file = document.getElementById('wb-person');
  const shown = file.querySelector('[data-when="open"]');
  const both = document.getElementById('wb-cases');
  const search = document.getElementById('wb-profile-search');
  const tagKept = people.querySelector('[data-people-tag]');
  const text = people.dataset;

  let subject = null;
  /** The sensitive notes the member asked to see, while the file stays open. */
  const revealed = new Set();

  const persons = () => [...list.querySelectorAll('[data-person]')];
  const personOf = (id) => persons().find((person) => person.dataset.person === id);
  const profile = () => shown.querySelector('[data-profile]');
  const show = (state) => {
    for (const part of file.querySelectorAll(':scope > [data-when]')) part.hidden = part.dataset.when !== state;
  };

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
    // The forms are written as text until htmx knows them.
    content.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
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
  async function readProfile(id) {
    const answer = await readOrNull(`${location.pathname}?${new URLSearchParams({ part: 'profile', subject: id })}`, { as: 'part' });
    if (signal.aborted || subject !== id) return;
    if (answer?.querySelector('[data-sign-in-again]')) {
      // The cases say how to sign in again.
      sendFileBack();
      shown.replaceChildren();
      show('none');
      document.getElementById('tab-cases').click();
      return void askToSignIn();
    }
    const fresh = answer?.querySelector('[data-profile]');
    if (!fresh) {
      show('none');
      return void notices.error(text.loadFailed);
    }
    sendFileBack();
    shown.replaceChildren(fresh);
    show('open');
    fresh.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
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
    readProfile(id);
  }

  // What was written of someone. Who just wrote a sensitive note still reads it.
  document.addEventListener('wb:person-changed', ({ detail }) => {
    if (detail.revealed) revealed.add(detail.revealed);
    if (detail.id === subject) readProfile(subject);
  }, { signal });

  // The lines were read again, with those of the cases.
  document.getElementById('wb-list').addEventListener('wb:list-read', ({ detail }) => {
    if (detail.people) {
      list.replaceChildren(...detail.people.children);
      people.querySelector('[data-people-tools]').hidden = !persons().length;
      people.querySelector('[data-people-title]').textContent = text.title.replace('{count}', persons().length);
      mark();
      keep();
    }
    drawCases();
  });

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
    if (isExtended) note.querySelector('[data-note-extended] input:not([type="hidden"])').focus();
    else note.querySelector('[data-note-extended] form').reset();
  }

  const noteOf = (within) => within.closest('[data-profile-note]');
  const STEPS = {
    'person-new': () => pickSomeone(true),
    'person-new-leave': () => pickSomeone(false),
    'note-reveal': (button) => reveal(noteOf(button)),
    'note-extend': (button) => extend(noteOf(button), true),
    'note-extend-leave': (button) => extend(noteOf(button), false),
  };

  people.addEventListener('click', ({ target }) => {
    // A button of the case file opened under its line is the case's own.
    if (target.closest('#wb-file')) return;
    const step = target.closest('[data-does]');
    if (step) return void STEPS[step.dataset.does]?.(step);
    const person = target.closest('[data-person]');
    if (person) return void open(person.dataset.person);
    const about = target.closest('[data-person-case]');
    if (!about) return;
    // Opening a case is written down; closing its line leaves it.
    if (about.dataset.personCase === openedCase()) leave();
    else openCase(about.dataset.personCase);
  });

  // A text of spaces isn't sent.
  people.addEventListener('submit', (event) => {
    if (![...event.target.elements].some((field) => field.required && !field.value.trim())) return;
    event.preventDefault();
    event.stopPropagation();
  }, { capture: true });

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
  }, { signal });

  // A link leads to someone's file, read once: loading the page again doesn't
  // come back to it.
  if (new URLSearchParams(location.search).has('profile')) history.replaceState(history.state, '', location.pathname);
  if (text.asked) open(text.asked);

  // Nothing of a file stays once the page is left.
  signal.addEventListener('abort', () => {
    revealed.clear();
    shown.replaceChildren();
  }, { once: true });
});
