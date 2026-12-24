// The behavioral filter (`components/security/antispam.html`): one screen at a time, the
// one of the address; what the thresholds would have done, as they move.
const PREFIX = '#antispam-';
const TIERS = ['ban', 'timeout', 'delete', 'log'];

function showScreen(panel, isMove = false) {
  const asked = location.hash.startsWith(PREFIX) ? location.hash.slice(PREFIX.length) : 'menu';
  const screens = [...panel.querySelectorAll('[data-screen]')];
  const shown = screens.find(({ dataset }) => dataset.screen === asked) ?? screens[0];
  for (const screen of screens) screen.hidden = screen !== shown;
  if (!isMove) return;
  shown.querySelector('h2[tabindex]')?.focus({ preventScroll: true });
  panel.scrollIntoView({ block: 'nearest' });
}

function followTiers(panel) {
  const least = {};
  for (const slider of panel.querySelectorAll('input[data-tier]')) {
    const { tier } = slider.dataset;
    least[tier] = Number(slider.value);
    panel.querySelector(`[data-tier-value="${tier}"]`).textContent = slider.value;
  }
  const bands = [...panel.querySelectorAll('[data-from]')].map((element) => ({
    element, from: Number(element.dataset.from), count: Number(element.dataset.count),
  }));
  for (const { element, from } of bands) element.dataset.band = TIERS.find((tier) => from >= least[tier]) ?? 'none';
  for (const said of panel.querySelectorAll('[data-projected]')) {
    const tier = said.dataset.projected;
    const next = least[TIERS[TIERS.indexOf(tier) - 1]] ?? Infinity;
    said.textContent = bands.filter(({ from }) => from >= least[tier] && from < next).reduce((sum, { count }) => sum + count, 0);
  }
}

function countPicked(panel) {
  for (const group of panel.querySelectorAll('[data-counts-picked]')) {
    const count = group.querySelectorAll('input:checked').length;
    group.querySelector('[data-picked]').textContent = count ? ` (${count})` : '';
  }
}

function start(panel) {
  showScreen(panel);
  countPicked(panel);
}

const panelsIn = (part) => [...(part.matches?.('[data-antispam]') ? [part] : []), ...part.querySelectorAll('[data-antispam]')];

document.addEventListener('input', ({ target }) => {
  const panel = target.closest('[data-antispam]');
  if (!panel) return;
  if (target.matches('input[data-tier]')) followTiers(panel);
  // The same setting is on two screens.
  if (target.dataset.same) for (const other of panel.querySelectorAll(`[data-same="${target.dataset.same}"]`)) other.value = target.value;
  countPicked(panel);
});
for (const type of ['change', 'reset']) {
  document.addEventListener(type, ({ target }) => {
    const panel = target.closest?.('[data-antispam]');
    // Once the fields took their value back.
    if (panel) setTimeout(() => {
      followTiers(panel);
      countPicked(panel);
    });
  });
}
/* The first field the browser refuses may be on another screen. */
let isGoing = false;
document.addEventListener('invalid', ({ target }) => {
  const screen = target.closest('[data-antispam] [data-screen]');
  if (!screen || isGoing) return;
  isGoing = true;
  setTimeout(() => { isGoing = false; });
  if (screen.hidden) location.hash = `${PREFIX}${screen.dataset.screen}`;
}, { capture: true });
addEventListener('hashchange', () => { for (const panel of panelsIn(document)) showScreen(panel, true); });
document.addEventListener('kotbo:added', ({ target }) => panelsIn(target).forEach(start));
panelsIn(document).forEach(start);
