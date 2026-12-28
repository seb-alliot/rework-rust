// A message of a campaign says when it leaves as its offset is written, as
// `offsetLabel` of `Campaigns.svelte`. Its texts are on `[data-campaign-steps]`.
const MINUTES_PER_HOUR = 60;
const MINUTES_PER_DAY = 1440;

function when(minutes, texts) {
  if (minutes === 0) return texts.dayZero;
  const distance = Math.abs(minutes);
  const [unit, size] = distance >= MINUTES_PER_DAY ? [texts.days, MINUTES_PER_DAY]
    : distance >= MINUTES_PER_HOUR ? [texts.hours, MINUTES_PER_HOUR]
    : [texts.minutes, 1];
  const counted = unit.replace('{count}', size === 1 ? distance : Math.round(distance / size));
  return (minutes < 0 ? texts.before : texts.after).replace('{unit}', counted);
}

document.addEventListener('input', ({ target }) => {
  if (!target.matches('[data-campaign-steps] [data-offset]')) return;
  const minutes = target.value === '' ? null : Number(target.value);
  const { dataset } = target.closest('[data-campaign-steps]');
  target.closest('[data-row]').querySelector('[data-when-sent]').textContent = when(minutes, dataset);
});
