// The file of a card, asked to the server when a card is opened. Its fields
// are saved as they change, the text once the typing stops: what differs from
// the card the server holds is sent, nothing else (`changed` names it). The subtasks,
// the links and the thread are drawn again by the server after each write of theirs.
import { notices } from 'kotbo/notices';
import { show } from 'kotbo/live-parts';
import { onPage } from 'kotbo/page';
import { dress } from 'kotbo/show';

const TYPING_WAIT = 700;
const MOST_LABELS = 10;
const LABEL_LENGTH = 30;
const MOST_CHECKS = 50;
const USUAL_KIND = 'TASK';
// A change of these shows elsewhere in the file.
const SHOWN_ELSEWHERE = ['columnId', 'type', 'assigneeId', 'parentId'];

onPage('#dl', (_, signal) => {
  const holder = () => document.getElementById('dl-card-holder');

  let file = null; // The open file.
  let saved = null; // Its card as the server holds it.
  let draft = null; // The same as the fields show it.
  let showsMore = false;
  let threadShown = 'all';
  let saveTimer;
  // A field the server writes its own way must not be sent again and again.
  let lastSent = '';
  let going = Promise.resolve();

  /** Why the server refused, in its own words. */
  function failure(xhr) {
    try {
      const { error } = JSON.parse(xhr.responseText);
      if (typeof error === 'string' && error) return error;
    } catch {
      // Never answered, or not in JSON.
    }
    return file.dataset.saveFailed;
  }

  async function partOf(id) {
    const { here } = document.getElementById('dl').dataset;
    const address = `${here}?card=${encodeURIComponent(id)}&part=1`;
    const response = await fetch(address);
    if (!response.ok) throw new Error(`${address}: ${response.status}`);
    return new DOMParser().parseFromString(await response.text(), 'text/html');
  }

  /** The fields take what is saved; `keepsText` leaves what is being typed. */
  function fill(keepsText = false) {
    if (!keepsText) {
      draft.title = saved.title;
      draft.description = saved.description ?? '';
    }
    Object.assign(draft, {
      columnId: saved.columnId,
      assigneeId: saved.assigneeId ?? '',
      priority: saved.priority ?? '',
      dueDate: saved.dueDate ?? '',
      labels: [...saved.labels],
      checklist: saved.checklist.map((entry) => ({ ...entry })),
      type: saved.type,
      estimate: saved.estimate,
      parentId: saved.parentId ?? '',
    });
    for (const field of file.querySelectorAll('[data-field]')) field.value = draft[field.dataset.field] ?? '';
    drawChecks();
    drawLabels();
    drawMore();
    drawTitle();
  }

  /** What differs between the fields and the saved card. */
  function changed() {
    const changes = {};
    const title = draft.title.trim();
    if (title && title !== saved.title) changes.title = title;
    const description = draft.description.trim() || null;
    if (description !== (saved.description ?? null)) changes.description = description;
    if ((draft.priority || null) !== (saved.priority ?? null)) changes.priority = draft.priority || null;
    if ((draft.dueDate || null) !== (saved.dueDate ?? null)) changes.dueDate = draft.dueDate || null;
    if (JSON.stringify(draft.labels) !== JSON.stringify(saved.labels)) changes.labels = draft.labels;
    if (JSON.stringify(draft.checklist) !== JSON.stringify(saved.checklist)) changes.checklist = draft.checklist;
    if (draft.type !== saved.type) changes.type = draft.type;
    const estimate = draft.estimate === null || draft.estimate === '' ? null : Math.max(0, Math.floor(Number(draft.estimate)));
    if (estimate !== (saved.estimate ?? null)) changes.estimate = estimate;
    if (draft.parentId !== (saved.parentId ?? '')) changes.parentId = draft.parentId || null;
    if (draft.columnId !== saved.columnId) changes.columnId = draft.columnId;
    if (draft.assigneeId !== (saved.assigneeId ?? '')) changes.assigneeId = draft.assigneeId || null;
    return changes;
  }

  function say(state, text) {
    const line = document.getElementById('dl-state');
    line.textContent = text ?? line.dataset[state];
    line.classList.toggle('dl-file__state--failed', state === 'failed');
  }

  function showError(text) {
    const error = document.getElementById('dl-error');
    error.textContent = text;
    error.hidden = !text;
  }

  function schedule() {
    if (!saved || !('mayEdit' in file.dataset)) return;
    const changes = changed();
    const sent = JSON.stringify(changes);
    if (sent === '{}' || sent === lastSent) return;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(save, 'title' in changes || 'description' in changes ? TYPING_WAIT : 0);
  }

  /** Saves what changed, after the save still going out if any. */
  function save() {
    clearTimeout(saveTimer);
    going = going.then(saveNow);
    return going;
  }

  /** Sends the form; done once the server answered. */
  function saveNow() {
    if (!file || !saved || !('mayEdit' in file.dataset)) return undefined;
    const changes = changed();
    const names = Object.keys(changes);
    if (!names.length) return undefined;
    lastSent = JSON.stringify(changes);
    say('saving');
    showError('');
    const form = document.getElementById('dl-card-form');
    form.elements.changed.value = names.join(',');
    form.elements.labels.value = JSON.stringify(draft.labels);
    form.elements.checklist.value = JSON.stringify(draft.checklist);
    // The thread isn't drawn again for the rest: a comment may be under edit there.
    if (names.some((name) => SHOWN_ELSEWHERE.includes(name))) form.setAttribute('hx-select-oob', form.dataset.around);
    else form.setAttribute('hx-select-oob', 'unset');
    return new Promise((answered) => {
      form.addEventListener('htmx:afterRequest', ({ detail }) => {
        if (signal.aborted) return;
        if (detail.successful) take(names);
        else {
          // A full step, a parent refused: the fields come back to what is saved.
          showError(failure(detail.xhr));
          say('failed');
          fill(true);
        }
        answered();
      }, { once: true });
      form.dispatchEvent(new Event('kotbo:sends'));
    });
  }

  /** What the server holds once it wrote `names`. */
  function take(names) {
    const { saved: card, assigned } = document.getElementById('dl-card-saved').dataset;
    saved = JSON.parse(card);
    say('saved', names.includes('assigneeId') && saved.assigneeId ? assigned : undefined);
    drawTitle();
    if (names.some((name) => SHOWN_ELSEWHERE.includes(name))) showAround();
  }

  // The fields.
  function drawTitle() {
    const kind = [...document.getElementById('dl-kind').options].find(({ value }) => value === saved.type);
    document.getElementById('dl-card-title').textContent = `${file.dataset.key} · ${kind?.textContent ?? ''}`;
  }

  /** The fields left folded while they are empty. */
  function drawMore() {
    const filled = {
      type: draft.type !== USUAL_KIND,
      priority: Boolean(draft.priority),
      estimate: draft.estimate !== null,
      parentId: Boolean(draft.parentId),
      labels: draft.labels.length > 0,
    };
    for (const part of file.querySelectorAll('[data-more]')) part.hidden = !(showsMore || filled[part.dataset.more]);
    const more = document.getElementById('dl-more');
    if (more) more.hidden = showsMore || Object.values(filled).every(Boolean);
  }

  function countChecks() {
    const total = draft.checklist.length;
    const done = draft.checklist.filter((entry) => entry.done).length;
    document.getElementById('dl-checks-count').textContent = total ? ` · ${done}/${total}` : '';
    const bar = document.getElementById('dl-checks-bar');
    bar.hidden = !total;
    bar.firstElementChild.style.width = total ? `${(done / total) * 100}%` : '0';
  }

  function drawChecks() {
    const model = document.getElementById('dl-check-row').content.firstElementChild;
    const rows = draft.checklist.map((entry) => {
      const row = model.cloneNode(true);
      const [box, text, remove] = [row.querySelector('input'), row.querySelector('.dl-check__text'), row.querySelector('button')];
      box.checked = Boolean(entry.done);
      box.setAttribute('aria-label', entry.text);
      text.textContent = entry.text;
      text.classList.toggle('dl-check__text--done', box.checked);
      box.addEventListener('change', () => {
        entry.done = box.checked;
        text.classList.toggle('dl-check__text--done', box.checked);
        countChecks();
        schedule();
      });
      remove?.setAttribute('aria-label', remove.dataset.label.replace('{text}', () => entry.text));
      remove?.addEventListener('click', () => {
        draft.checklist = draft.checklist.filter((other) => other !== entry);
        drawChecks();
        schedule();
      });
      return row;
    });
    document.getElementById('dl-checks').replaceChildren(...rows);
    countChecks();
  }

  /** The hue of a label's dot, drawn from its letters as the server does. */
  function hueOf(label) {
    let hash = 0;
    for (const letter of label) hash = (hash * 31 + letter.charCodeAt(0)) % 360;
    return hash;
  }

  function drawLabels() {
    const model = document.getElementById('dl-label-chip').content.firstElementChild;
    const chips = draft.labels.map((label) => {
      const chip = model.cloneNode(true);
      const remove = chip.querySelector('button');
      chip.querySelector('.dl-dot').style.background = `hsl(${hueOf(label)} 65% 50%)`;
      chip.querySelector('.dl-chip__name').textContent = label;
      remove?.setAttribute('aria-label', remove.dataset.label.replace('{label}', () => label));
      remove?.addEventListener('click', () => {
        draft.labels = draft.labels.filter((other) => other !== label);
        drawLabels();
        drawMore();
        schedule();
      });
      return chip;
    });
    document.getElementById('dl-labels').replaceChildren(...chips);
  }

  /** What Enter adds from a field under a list of the card. */
  function addOnEnter(event) {
    const { target } = event;
    if (event.key !== 'Enter' || !['dl-new-check', 'dl-new-label'].includes(target.id)) return;
    event.preventDefault();
    if (target.id === 'dl-new-check') {
      const text = target.value.trim();
      if (text && draft.checklist.length < MOST_CHECKS) draft.checklist.push({ id: crypto.randomUUID().slice(0, 12), text, done: false });
      drawChecks();
    } else {
      const label = target.value.trim().slice(0, LABEL_LENGTH);
      if (label && !draft.labels.includes(label) && draft.labels.length < MOST_LABELS) draft.labels.push(label);
      drawLabels();
      drawMore();
    }
    target.value = '';
    schedule();
  }

  // The thread.
  function showThread() {
    const lines = [...document.querySelectorAll('#dl-thread .dl-thread > li')];
    const onlyComments = threadShown === 'comments';
    let shown = 0;
    for (const line of lines) {
      line.hidden = onlyComments && !('comment' in line.dataset);
      if (!line.hidden) shown += 1;
    }
    const empty = document.getElementById('dl-thread-empty');
    if (empty) {
      empty.hidden = shown > 0;
      empty.textContent = empty.dataset[threadShown];
    }
    for (const pill of file.closest('dialog').querySelectorAll('[data-thread]')) pill.setAttribute('aria-pressed', String(pill.dataset.thread === threadShown));
  }

  /** What the server drew again around the fields takes what is under edit. */
  function showAround() {
    for (const id of ['dl-step', 'dl-parent']) {
      const select = document.getElementById(id);
      select.value = draft[select.dataset.field];
    }
    showThread();
  }

  // Opening and closing.
  async function open(id) {
    let content;
    try {
      // What the open card still has to save goes first.
      [content] = await Promise.all([partOf(id), file ? save() : null]);
    } catch {
      if (!signal.aborted) notices.error(holder().dataset.failed);
      return;
    }
    if (signal.aborted) return;
    const dialog = content.getElementById('dl-card');
    // A card the list doesn't have, in an old address for instance.
    if (!dialog) return;
    holder().replaceChildren(document.adoptNode(dialog));
    dress(dialog);
    file = document.getElementById('dl-file');
    saved = JSON.parse(document.getElementById('dl-card-saved').dataset.saved);
    draft = {};
    showsMore = false;
    threadShown = 'all';
    lastSent = '';
    fill();
    dialog.addEventListener('close', () => close(dialog));
    dialog.showModal();
  }

  function close(dialog) {
    const done = saved ? save() : going;
    done.finally(() => {
      if (signal.aborted) return;
      // Unless another card was opened meanwhile.
      if (holder().firstElementChild === dialog) {
        holder().replaceChildren();
        file = null;
        saved = null;
        draft = null;
      }
      show(location.href, { isAsked: false });
    });
  }

  document.addEventListener('click', ({ target }) => {
    const named = target.closest('[data-opens-card]');
    const card = target.closest('.dl-card');
    if (named) open(named.dataset.opensCard);
    else if (card && !target.closest('.dl-card__menu')) open(card.dataset.card);
  }, { signal });

  document.addEventListener('keydown', (event) => {
    if (event.target.matches?.('.dl-card') && (event.key === 'Enter' || event.key === ' ')) {
      event.preventDefault();
      open(event.target.dataset.card);
    } else if (file) addOnEnter(event);
  }, { signal });

  document.addEventListener('input', ({ target }) => {
    if (!file?.contains(target)) return;
    const name = target.dataset.field;
    if (!name || !draft) return;
    draft[name] = name === 'estimate' && target.value === '' ? null : target.value;
    drawMore();
    schedule();
  }, { signal });

  document.addEventListener('submit', (event) => {
    if (event.target.id !== 'dl-card-form') return;
    event.preventDefault();
    save();
  }, { signal });

  document.addEventListener('click', ({ target }) => {
    const button = target.closest('#dl-card :is(button, a)');
    if (!button) return;
    const comment = button.closest('.dl-comment');
    if (button.id === 'dl-more') {
      showsMore = true;
      drawMore();
    } else if (button.dataset.thread) {
      threadShown = button.dataset.thread;
      showThread();
    } else if (button.dataset.does === 'edit-comment' || button.dataset.does === 'cancel-comment') {
      const edit = comment.querySelector('.dl-comment__edit');
      edit.reset();
      edit.hidden = button.dataset.does === 'cancel-comment';
      comment.querySelector('.dl-comment__body').hidden = !edit.hidden;
    } else if (button.matches('a.dl-ref')) save();
  }, { signal });

  // What the forms of the file wrote; the one of its fields hears of its own answer.
  document.addEventListener('htmx:afterRequest', ({ target, detail }) => {
    const { elt, successful } = detail;
    if (!file || !successful || elt.id === 'dl-card-form' || detail.requestConfig.verb === 'get') return;
    if (elt.id === 'dl-card-removal') {
      // Nothing of it is left to save.
      clearTimeout(saveTimer);
      saved = null;
      target.closest('dialog').close();
      return;
    }
    if (!target.closest('#dl-card')) return;
    if (elt.matches('#dl-subtask-form, #dl-comment-form')) elt.reset();
    if (elt.id === 'dl-link-form') {
      document.getElementById('dl-link-search').value = '';
      document.getElementById('dl-link-found').replaceChildren();
    }
    showAround();
  }, { signal });

  // The refusal of a save is told in the file, not over the page.
  document.addEventListener('htmx:responseError', (event) => {
    if (event.target.id === 'dl-card-form') event.stopImmediatePropagation();
  }, { capture: true, signal });

  // A card named in the address opens with the page.
  const asked = new URLSearchParams(location.search).get('card');
  if (asked) open(asked);
  signal.addEventListener('abort', () => clearTimeout(saveTimer), { once: true });
});
