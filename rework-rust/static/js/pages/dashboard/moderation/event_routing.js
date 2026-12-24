// The kinds of events the bot writes and their channels, in `[data-event-routing]`:
// the search, the filters and the counts follow what the member changes, before
// it is saved.
const plain = (text) => text.normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase().trim();
const filled = (text, values) => text.replace(/\{(\w+)\}/g, (_, name) => values[name]);

function follow(page) {
  const rows = [...page.querySelectorAll('[data-event]')].map((element) => ({
    element,
    words: plain(element.dataset.event),
    isOn: element.querySelector('[name^="enabled_"]'),
    channel: element.querySelector('[name^="channel_"]'),
    test: element.querySelector('[data-tests]'),
  }));

  // The channels are in the page once, not once by event. `search_select.js`
  // reads them next.
  const channels = [...page.querySelector('[data-channels]').content.children];
  for (const { channel } of rows) {
    channel.append(...channels.filter(({ value }) => value !== channel.value).map((option) => option.cloneNode(true)));
  }

  const stateOf = ({ isOn, channel }) => `${isOn.checked} ${channel.value}`;
  const saved = new Map(rows.map((row) => [row, stateOf(row)]));
  const kept = {
    all: () => true,
    on: ({ isOn }) => isOn.checked,
    off: ({ isOn }) => !isOn.checked,
    dedicated: ({ isOn, channel }) => isOn.checked && Boolean(channel.value),
  };
  const search = page.querySelector('[data-searches]');
  const filters = [...page.querySelectorAll('[data-shows]')];
  let shown = 'all';

  function show() {
    const wanted = plain(search.value);
    const found = rows.filter(({ words }) => words.includes(wanted));
    for (const row of rows) {
      const { element, channel, test } = row;
      element.hidden = !(found.includes(row) && kept[shown](row));
      const goesNowhere = !channel.value && element.dataset.hasFallback === undefined;
      const isChanged = stateOf(row) !== saved.get(row);
      element.querySelector('[data-goes-nowhere]').hidden = !goesNowhere;
      // The bot tries what is saved.
      test.disabled = isChanged || goesNowhere;
      test.title = isChanged ? test.dataset.saveFirst : goesNowhere ? test.dataset.nowhere : '';
    }
    for (const filter of filters) {
      filter.querySelector('.filters__count').textContent = found.filter(kept[filter.dataset.shows]).length;
      if (filter.dataset.shows === shown) filter.setAttribute('aria-current', 'true');
      else filter.removeAttribute('aria-current');
    }
    for (const group of page.querySelectorAll('[data-events]')) {
      const own = rows.filter(({ element }) => group.contains(element));
      const on = own.filter(kept.on).length;
      group.hidden = own.every(({ element }) => element.hidden);
      const count = group.querySelector('[data-count]');
      count.textContent = filled(count.dataset.count, { on, total: own.length });
      group.querySelector('[data-turns="on"]').disabled = on === own.length;
      group.querySelector('[data-turns="off"]').disabled = on === 0;
    }
    page.querySelector('[data-no-match]').hidden = rows.some(({ element }) => !element.hidden);
    const summary = page.querySelector('[data-summary]');
    summary.textContent = filled(summary.dataset.summary, { on: rows.filter(kept.on).length, total: rows.length });
    const dedicated = page.querySelector('[data-dedicated]');
    const n = rows.filter(kept.dedicated).length;
    dedicated.textContent = ` · ${filled(dedicated.dataset.dedicated, { n })}`;
    dedicated.hidden = n === 0;
  }

  page.addEventListener('change', show);
  search.addEventListener('input', show);
  page.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-shows], [data-turns]');
    if (!button) return;
    if (button.dataset.shows) shown = button.dataset.shows;
    else {
      const group = button.closest('[data-events]');
      for (const { element, isOn } of rows) if (group.contains(element)) isOn.checked = button.dataset.turns === 'on';
    }
    show();
  });
  show();
}

document.querySelectorAll('[data-event-routing]').forEach(follow);
// Drawn again by htmx. `search_select.js` waits for `kotbo:added`, sent next.
document.addEventListener('kotbo:replaced', ({ target }) => target.querySelectorAll('[data-event-routing]').forEach(follow));
