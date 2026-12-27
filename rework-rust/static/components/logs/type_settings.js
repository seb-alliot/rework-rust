// The kinds of logs (`components/logs/type_settings.html`): the search, the filters and
// where each one goes follow what changes, before it is saved.
const plain = (text) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

const FILTERS = {
  all: () => true,
  on: ({ isOn }) => isOn,
  off: ({ isOn }) => !isOn,
  dedicated: ({ isOn, channel }) => isOn && Boolean(channel),
};

function follow(card) {
  const said = card.dataset;
  const search = card.querySelector('[data-searches]');
  const buttons = [...card.querySelectorAll('[data-shows]')];
  const rows = [...card.querySelectorAll('[data-type]')].map((element) => {
    const list = element.querySelector('select');
    const toggle = element.querySelector('.toggle');
    return {
      element,
      words: plain(element.dataset.words),
      get isOn() { return toggle.checked; },
      get channel() { return list.value; },
      get name() {
        // `#name`, as the server writes the inherited one.
        const { glyph = '', name = '' } = list.value ? list.selectedOptions[0].dataset : {};
        return glyph + name;
      },
    };
  });
  const stateOf = ({ isOn, channel }) => `${isOn} ${channel}`;
  const saved = new Map(rows.map((row) => [row, stateOf(row)]));
  let shown = 'all';

  function showRow(row) {
    const { element, isOn } = row;
    // The same order as the bot: the module, the kind, the family, the server.
    const goesTo = element.dataset.moduleChannel || row.name || element.dataset.inherited;
    const part = (name) => element.querySelector(`[data-${name}]`);
    part('goes-nowhere').hidden = !isOn || Boolean(goesTo);
    part('goes-to').hidden = !isOn || !goesTo;
    part('goes-to').textContent = said.destination.replace('{channel}', () => goesTo);
    part('is-dedicated').hidden = !isOn || !goesTo || !row.channel;
    // Not the list itself: turned off, it would no longer be sent.
    const picker = element.querySelector('.channel-select__button');
    if (picker) picker.disabled = !isOn;
    const isChanged = stateOf(row) !== saved.get(row);
    const test = part('tests');
    test.disabled = !isOn || !goesTo || isChanged;
    test.title = isChanged ? said.saveFirst : !isOn || !goesTo ? said.nowhere : said.test;
  }

  function show() {
    const words = plain(search.value.trim()).split(/\s+/).filter(Boolean);
    const found = rows.filter((row) => words.every((word) => row.words.includes(word)));
    for (const row of rows) {
      showRow(row);
      row.element.hidden = !(found.includes(row) && FILTERS[shown](row));
    }
    for (const button of buttons) {
      const { shows } = button.dataset;
      button.querySelector('.filters__count').textContent = found.filter(FILTERS[shows]).length;
      if (shows === shown) button.setAttribute('aria-current', 'true');
      else button.removeAttribute('aria-current');
    }
    for (const family of card.querySelectorAll('[data-family]')) family.hidden = !family.querySelector('[data-type]:not([hidden])');
    const count = rows.filter(({ element }) => !element.hidden).length;
    card.querySelector('[data-no-match]').hidden = count > 0;
    card.querySelector('[data-says-count]').textContent = said.count.replace('{shown}', count).replace('{total}', said.total);
  }

  search.addEventListener('input', show);
  card.addEventListener('change', show);
  card.addEventListener('reset', () => setTimeout(show));
  card.addEventListener('click', ({ target }) => {
    const button = target.closest('[data-shows]');
    if (!button) return;
    shown = button.dataset.shows;
    show();
  });
  show();
}

/* `position: sticky` doesn't say when it holds. */
function checkBars() {
  for (const bar of document.querySelectorAll('[data-sticks]')) {
    bar.classList.toggle('is-stuck', bar.getBoundingClientRect().top <= parseFloat(getComputedStyle(bar).top) + 0.5);
  }
}

const cardsIn = (part) => [...(part.matches?.('[data-log-types]') ? [part] : []), ...part.querySelectorAll('[data-log-types]')];
for (const card of cardsIn(document)) follow(card);
document.addEventListener('kotbo:added', ({ target }) => cardsIn(target).forEach(follow));
addEventListener('scroll', checkBars, { passive: true, capture: true });
checkBars();
