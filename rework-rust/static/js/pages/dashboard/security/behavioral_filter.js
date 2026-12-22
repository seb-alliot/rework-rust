// The thresholds of the behavioral filter, as they move: the value beside each,
// the tier of each band of scores, and what they would have done over 14 days.
const TIERS = ['log', 'delete', 'timeout', 'ban'];
const sliders = Object.fromEntries(TIERS.map((tier) => [tier, document.querySelector(`input[data-tier="${tier}"]`)]));
const threshold = (tier) => Number(sliders[tier]?.value ?? 0);

/** The tier a score from `from` falls in. */
function tierOf(from) {
  for (const tier of [...TIERS].reverse()) if (from >= threshold(tier)) return tier;
  return 'none';
}

function follow() {
  for (const slider of Object.values(sliders)) {
    const shown = document.querySelector(`[data-shows="${slider.name}"]`);
    if (shown) shown.textContent = slider.value;
  }
  const counts = { log: 0, delete: 0, timeout: 0, ban: 0, none: 0 };
  for (const band of document.querySelectorAll('[data-spam-chart] [data-from]')) {
    const tier = tierOf(Number(band.dataset.from));
    counts[tier] += Number(band.dataset.count);
    const bar = band.querySelector('.spam-band__bar');
    bar.className = `spam-band__bar spam-tier--${tier}`;
  }
  for (const tile of document.querySelectorAll('[data-projected]')) tile.textContent = counts[tile.dataset.projected];
}

for (const slider of Object.values(sliders)) slider?.addEventListener('input', follow);
