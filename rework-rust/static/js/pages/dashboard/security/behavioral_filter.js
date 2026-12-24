// The thresholds of the behavioral filter, as they move: the value beside each,
// the tier of each band of scores, and what they would have done over 14 days.
const TIERS = ['log', 'delete', 'timeout', 'ban'];
const sliderOf = (tier) => document.querySelector(`input[data-tier="${tier}"]`);

/** The tier a score from `from` falls in. */
function tierOf(from) {
  return [...TIERS].reverse().find((tier) => from >= Number(sliderOf(tier)?.value ?? 0)) ?? 'none';
}

function follow() {
  for (const tier of TIERS) {
    const slider = sliderOf(tier);
    const shown = slider && document.querySelector(`[data-shows="${slider.name}"]`);
    if (shown) shown.textContent = slider.value;
  }
  const counts = { log: 0, delete: 0, timeout: 0, ban: 0, none: 0 };
  for (const band of document.querySelectorAll('[data-spam-chart] [data-from]')) {
    const tier = tierOf(Number(band.dataset.from));
    counts[tier] += Number(band.dataset.count);
    band.querySelector('.spam-band__bar').className = `spam-band__bar spam-tier--${tier}`;
  }
  for (const tile of document.querySelectorAll('[data-projected]')) tile.textContent = counts[tile.dataset.projected];
}

document.addEventListener('input', ({ target }) => {
  if (target.matches('input[data-tier]')) follow();
});
