// What a tier is called. `say(key, values)` gives the texts of the page.
import { ACTIONS, WITH_DURATION } from './tiers.js';

export function labelsIn(say) {
  const weightLabel = (weight) => say(weight === 0 ? 'da_automod_warn_weight_0' : weight === 3 ? 'aegis_weight_3' : weight === 2 ? 'aegis_weight_2' : 'aegis_weight_1');
  function shortDuration(seconds) {
    if (!seconds) return say('sc_not_applicable');
    if (seconds < 60) return `${seconds}s`;
    const minutes = Math.floor(seconds / 60);
    if (minutes < 60) return `${minutes}m`;
    const hours = Math.floor(minutes / 60);
    if (hours < 24) return `${hours}h`;
    return say('home_short_days', { n: Math.floor(hours / 24) });
  }
  const typeLabel = (tier) => (tier.weight === 0 ? say('fmt_type_reminder') : say('fmt_type_warn'));
  function summaryLabel(tier) {
    const base = tier.action === 'WARN' ? typeLabel(tier) : say(ACTIONS.find(([action]) => action === tier.action)?.[1] ?? tier.action);
    return WITH_DURATION.includes(tier.action) && tier.durationSeconds ? `${base} ${shortDuration(tier.durationSeconds)}` : base;
  }
  return { weightLabel, shortDuration, summaryLabel };
}
