// The detailed file of a member: the dialog of the sanctions, the logs filtered
// where they are as they are searched, the languages named by the browser.
import { writeDates } from 'kotbo/dates';
import { showSearched } from 'kotbo/search-focus';

const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr' : 'en';

function nameLanguages(root) {
  for (const language of root.querySelectorAll('[data-language-name]')) {
    try {
      language.textContent = new Intl.DisplayNames([LANGUAGE], { type: 'language' }).of(language.dataset.languageName);
    } catch {
      // Not a language the browser knows: its code stays.
    }
  }
}

/** Writes the dialog of the sanctions after the one picked. */
function describe(form) {
  const { type, reason, durationMs } = form.elements;
  const action = JSON.parse(form.dataset.actions).find(({ value }) => value === type.value);
  const lasting = form.querySelector('[data-lasting]');
  const submit = form.querySelector('[data-submit]');
  lasting.hidden = lasting.disabled = action.value !== 'TIMEOUT';
  form.closest('dialog').querySelector('.modal__title').textContent = action.asks;
  const said = { reason: reason.value.trim() || form.dataset.usualReason, duration: durationMs.selectedOptions[0].text };
  form.querySelector('[data-about]').textContent = action.about.replace(/\{(reason|duration)\}/g, (_, name) => said[name]);
  submit.textContent = action.label;
  submit.classList.toggle('btn-danger', action.is_danger);
  submit.classList.toggle('btn-primary', !action.is_danger);
}

document.addEventListener('input', ({ target }) => {
  const form = target.closest('[data-member-action]');
  if (form) describe(form);
});

document.addEventListener('click', ({ target }) => {
  const picks = target.closest('[data-picks-action]');
  if (picks) {
    const form = document.getElementById(picks.dataset.opens).querySelector('[data-member-action]');
    form.elements.type.value = picks.dataset.picksAction;
    describe(form);
  }
  // A sensitive note of the cell.
  const shows = target.closest('[data-shows-note]');
  if (shows) shows.replaceWith(shows.nextElementSibling.content.cloneNode(true));
  // The link itself reads the messages again.
  const messages = target.closest('[data-clears-messages]') && document.getElementById('case-message-filters');
  if (!messages) return;
  const { q, channel, from, to, deleted } = messages.elements;
  for (const field of [q, channel, from, to]) field.value = '';
  deleted.checked = true;
  showSearched(messages.id);
});

document.addEventListener('htmx:afterRequest', ({ detail: { elt, successful, xhr } }) => {
  if (!successful) return;
  if (elt.matches('form[data-resets]')) elt.reset();
  // The window over a page reads its file again by itself.
  if (xhr.status === 204 && elt.matches('[data-changes-sheet]') && elt.closest('[data-sheet-window]')) {
    elt.dispatchEvent(new CustomEvent('kotbo:written', { bubbles: true, cancelable: true, detail: {} }));
  }
});

function startLogs(filters, root) {
  const list = root.querySelector('[data-logs]');
  const count = root.querySelector('[data-log-count]');
  const logs = [...list.children];
  const { q, module, source, from, to, order } = filters.elements;

  const filter = () => {
    const searched = q.value.trim().toLowerCase();
    // Both days count whole, where the browser is.
    const first = from.value ? new Date(`${from.value}T00:00:00`).getTime() : -Infinity;
    const last = to.value ? new Date(`${to.value}T23:59:59.999`).getTime() : Infinity;
    let shown = 0;
    for (const log of logs) {
      const at = Number(log.dataset.at);
      log.hidden = (module.value && log.dataset.module !== module.value)
        || (source.value && log.dataset.source !== source.value)
        || at < first || at > last
        || !log.dataset.searched.includes(searched);
      if (!log.hidden) shown += 1;
    }
    const way = order.value === 'asc' ? 1 : -1;
    list.append(...logs.toSorted((a, b) => (Number(a.dataset.at) - Number(b.dataset.at)) * way));
    count.textContent = count.dataset.logCount.replace('{shown}', shown);
    list.hidden = shown === 0;
    root.querySelector('[data-no-log]').hidden = shown > 0;
  };
  // The search is out of the form, in the dialog it opens.
  q.addEventListener('input', filter);
  filters.addEventListener('input', filter);
  filters.addEventListener('submit', (event) => event.preventDefault());
  root.querySelector('[data-clears-logs]').addEventListener('click', () => {
    // The order isn't a filter: it stays.
    for (const field of [q, module, source, from, to]) field.value = '';
    showSearched(filters.id);
    filter();
  });
  filter();
}

/** What `root` holds, once. */
function start(root) {
  nameLanguages(root);
  root.querySelectorAll('[data-member-action]').forEach(describe);
  const logs = root.querySelector('[data-log-filters]');
  if (!logs || logs.dataset.isDressed !== undefined) return;
  logs.dataset.isDressed = '';
  // The parts of a window over the page, not those of the page.
  startLogs(logs, logs.closest('[data-sheet-window]') ?? document);
}
start(document);
document.addEventListener('kotbo:added', ({ target }) => start(target));
document.addEventListener('kotbo:replaced', ({ target }) => writeDates(target));
