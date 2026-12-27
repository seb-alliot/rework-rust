// The page of the recruitment. The list, its filters and the open candidature
// are in the address: `live_parts.js` reads the parts again, this script asks
// for them when a filter changes or a key moves along the list. What is written
// draws the whole page again (`swapped_forms.js`). It also says where the notes
// are, which are saved when their field is left, and shows the script of a form of
// Google.
import { notices } from 'kotbo/notices';
import { show } from 'kotbo/live-parts';
import { onPage } from 'kotbo/page';

const SEARCH_WAIT = 250;
const PLACEHOLDER = 'YOUR_API_KEY';

onPage('#recruitment', (_, signal) => {
  // The filters.
  const filters = () => [...document.querySelectorAll('.rc__tools [data-filter]')];

  function applyFilters() {
    const address = new URL(location.href);
    for (const { name, value } of filters()) {
      if (value) address.searchParams.set(name, value);
      else address.searchParams.delete(name);
    }
    show(address.pathname + address.search);
  }

  let waiting;
  document.addEventListener('input', ({ target }) => {
    if (!target.matches('.rc__tools input[data-filter]')) return;
    clearTimeout(waiting);
    waiting = setTimeout(applyFilters, SEARCH_WAIT);
  }, { signal });
  document.addEventListener('change', ({ target }) => {
    if (target.matches('.rc__tools select[data-filter]')) applyFilters();
  }, { signal });

  // The list keeps its place when it is drawn again.
  let scrolled = 0;
  document.addEventListener('scroll', ({ target }) => {
    if (target.matches?.('.rc-list')) scrolled = target.scrollTop;
  }, { capture: true, passive: true, signal });

  function showOpenRow() {
    const list = document.querySelector('.rc-list');
    if (!list) return;
    list.scrollTop = scrolled;
    const row = list.querySelector('[aria-current]');
    if (!row) return;
    // Within the list only: the page itself doesn't move.
    const { top, bottom } = row.getBoundingClientRect();
    const around = list.getBoundingClientRect();
    if (top < around.top) list.scrollTop -= around.top - top;
    else if (bottom > around.bottom) list.scrollTop += bottom - around.bottom;
  }
  showOpenRow();

  document.addEventListener('kotbo:replaced', ({ target }) => {
    if (target.id === 'recruitment') sayKeys();
    else if (target.id !== 'rc-board') return;
    // A link of the part may have dropped the filters.
    const asked = new URLSearchParams(location.search);
    for (const field of filters()) if (field !== document.activeElement) field.value = asked.get(field.name) ?? '';
    showOpenRow();
  }, { signal });

  // J and K anywhere, the arrows in the list.
  function move(step) {
    const rows = [...document.querySelectorAll('.rc-row')];
    if (!rows.length) return;
    const at = rows.findIndex((row) => row.hasAttribute('aria-current'));
    const next = rows[Math.min(rows.length - 1, Math.max(0, at + step))];
    if (next !== rows[at]) next.click();
  }

  document.addEventListener('keydown', (event) => {
    if (document.querySelector('dialog[open], [popover]:popover-open')) return;
    const arrow = event.target.closest?.('.rc-list') && { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (arrow) {
      event.preventDefault();
      move(arrow);
      return;
    }
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (event.target.closest?.('input, textarea, select, [contenteditable="true"]')) return;
    if (event.key === 'j') move(1);
    else if (event.key === 'k') move(-1);
  }, { signal });

  // The notes, saved when their field is left.
  const sayUnder = (form, text) => {
    document.getElementById(`${form.elements.notes.id}-help`).textContent = text;
  };
  document.addEventListener('input', ({ target }) => {
    const form = target.closest('form[data-notes]');
    if (form) sayUnder(form, form.dataset.hint);
  }, { signal });
  document.addEventListener('htmx:beforeRequest', ({ target }) => {
    if (target.matches('form[data-notes]')) sayUnder(target, target.dataset.saving);
  }, { signal });
  document.addEventListener('htmx:afterRequest', ({ target, detail }) => {
    if (!target.matches('form[data-notes]') || !target.isConnected) return;
    sayUnder(target, detail.successful ? target.dataset.written : target.dataset.hint);
  }, { signal });

  // The grades are those of the hierarchy picked, the lowest one first.
  document.addEventListener('change', ({ target }) => {
    if (target.id !== 'rc-hierarchy') return;
    const grades = JSON.parse(target.dataset.grades)[target.value] ?? [];
    const grade = document.getElementById('rc-grade');
    grade.replaceChildren(grade.options[0], ...grades.map((name) => new Option(name, name)));
    grade.value = grades[0] ?? '';
    grade.disabled = !target.value;
    document.getElementById('rc-grade-field').hidden = !target.value;
  }, { signal });

  // The keys made since the page opened: the server never gives them again.
  const fresh = new Map();

  // A click around the key doesn't close it: it is shown once.
  document.addEventListener('click', (event) => {
    if (event.target.id === 'rc-key') event.stopPropagation();
  }, { capture: true, signal });

  // The key just made, and the shortcut that saves the script on this computer.
  function sayKeys() {
    const made = document.querySelector('[data-key-of]');
    if (made) fresh.set(made.dataset.keyOf, document.getElementById('rc-key-code').textContent);
    const saveStep = document.querySelector('[data-save-step]');
    if (!saveStep) return;
    const isApple = /Mac|iPhone|iPad|iPod/.test(navigator.platform || navigator.userAgent);
    saveStep.textContent = saveStep.dataset.saveStep.replace('{mod}', isApple ? '⌘' : 'Ctrl');
  }
  sayKeys();

  // The script of a form, with its key when it was made here.
  document.addEventListener('click', async ({ target }) => {
    const button = target.closest('button[data-script]');
    if (!button) return;
    const dialog = document.getElementById('rc-script');
    const about = dialog.querySelector('[data-script-of]');
    button.disabled = true;
    try {
      const response = await fetch(button.dataset.script);
      if (signal.aborted) return;
      if (!response.ok) throw new Error(`${button.dataset.script}: ${response.status}`);
      const { script } = await response.json();
      if (signal.aborted) return;
      const key = fresh.get(button.dataset.form);
      const shown = key ? script.replace(PLACEHOLDER, () => key) : script;
      document.getElementById('rc-script-code').textContent = shown;
      document.getElementById('rc-script-key-step').hidden = !shown.includes(PLACEHOLDER);
      dialog.querySelector('.modal__description').textContent = about.dataset.scriptOf.replace('{name}', () => button.dataset.name);
      dialog.showModal();
    } catch {
      if (!signal.aborted) notices.error(about.dataset.failed);
    } finally {
      button.disabled = false;
    }
  }, { signal });
  signal.addEventListener('abort', () => clearTimeout(waiting), { once: true });
});
