// The detailed file of a member: the dialog of the sanctions, the messages read
// again and the logs filtered where they are as they are searched, the languages
// named by the browser.
import { writeDates } from 'kotbo/dates';
import { show } from 'kotbo/live-parts';
import { showSearched } from 'kotbo/search-focus';

const SEARCHES_AFTER = 300;
const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr' : 'en';

for (const language of document.querySelectorAll('[data-language-name]')) {
  try {
    language.textContent = new Intl.DisplayNames([LANGUAGE], { type: 'language' }).of(language.dataset.languageName);
  } catch {
    // Not a language the browser knows: its code stays.
  }
}

const form = document.querySelector('[data-member-action]');
if (form) {
  const actions = JSON.parse(form.dataset.actions);
  const { type, reason, durationMs } = form.elements;
  const lasting = form.querySelector('[data-lasting]');
  const submit = form.querySelector('[data-submit]');
  const reasonSent = () => reason.value.trim() || form.dataset.usualReason;

  const describe = () => {
    const action = actions.find(({ value }) => value === type.value);
    lasting.hidden = lasting.disabled = action.value !== 'TIMEOUT';
    document.getElementById('member-action-title').textContent = action.asks;
    const said = { reason: reasonSent(), duration: durationMs.selectedOptions[0].text };
    form.querySelector('[data-about]').textContent = action.about.replace(/\{(reason|duration)\}/g, (_, name) => said[name]);
    submit.textContent = action.label;
    submit.classList.toggle('btn-danger', action.is_danger);
    submit.classList.toggle('btn-primary', !action.is_danger);
    form.dataset.says = action.done;
    form.dataset.warning = action.unrecorded;
  };
  form.addEventListener('input', describe);
  form.addEventListener('kotbo:write', ({ detail }) => {
    detail.bodies = detail.bodies.map((body) => ({ ...body, reason: reasonSent() }));
  });
  document.addEventListener('click', ({ target }) => {
    const picks = target.closest('[data-picks-action]');
    if (!picks) return;
    type.value = picks.dataset.picksAction;
    describe();
  });
  describe();
}

const messages = document.querySelector('[data-message-filters]');
if (messages) {
  const { q, channel, from, to, deleted } = messages.elements;
  let typing;

  const search = () => {
    clearTimeout(typing);
    const asked = { q: q.value.trim(), channel: channel.value, from: from.value, to: to.value, filtered: deleted.checked ? '' : '1' };
    const values = new URLSearchParams(Object.entries(asked).filter(([, value]) => value));
    show(values.size ? `${messages.action}?${values}` : messages.action);
  };
  q.addEventListener('input', () => {
    clearTimeout(typing);
    typing = setTimeout(search, SEARCHES_AFTER);
  });
  messages.addEventListener('change', search);
  messages.addEventListener('submit', (event) => {
    event.preventDefault();
    search();
  });
  document.addEventListener('kotbo:replaced', ({ target }) => writeDates(target));
  document.addEventListener('click', ({ target }) => {
    if (!target.closest('[data-clears-messages]')) return;
    // The link itself reads the messages again.
    clearTimeout(typing);
    for (const field of [q, channel, from, to]) field.value = '';
    deleted.checked = true;
    showSearched(messages.id);
  });
}

const filters = document.querySelector('[data-log-filters]');
if (filters) {
  const list = document.querySelector('[data-logs]');
  const count = document.querySelector('[data-log-count]');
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
    document.querySelector('[data-no-log]').hidden = shown > 0;
  };
  // The search is out of the form, in the dialog it opens.
  q.addEventListener('input', filter);
  filters.addEventListener('input', filter);
  filters.addEventListener('submit', (event) => event.preventDefault());
  document.querySelector('[data-clears-logs]').addEventListener('click', () => {
    // The order isn't a filter: it stays.
    for (const field of [q, module, source, from, to]) field.value = '';
    showSearched(filters.id);
    filter();
  });
  filter();
}
