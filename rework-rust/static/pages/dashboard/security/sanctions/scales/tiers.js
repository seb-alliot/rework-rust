// The tiers of a scale: a flat list, as the bot applies it, where the identical ones that
// follow each other are shown as one line « × N ».
export const MAX_REPEAT = 50;
export const DEFAULT_DURATION = 3600;
export const WITH_DURATION = ['TIMEOUT', 'TEMP_BAN'];
export const ACTIONS = [['WARN', 'sc_action_warn'], ['TIMEOUT', 'sc_action_timeout'], ['KICK', 'sc_action_kick'], ['TEMP_BAN', 'sc_action_temp_ban'], ['BAN', 'sc_action_ban'], ['SOFTBAN', 'sc_action_softban']];

const sameTier = (a, b) => a.action === b.action && (a.durationSeconds ?? null) === (b.durationSeconds ?? null)
  && (a.action !== 'WARN' || a.weight === b.weight) && (a.customReason || '') === (b.customReason || '');
export function groupsOf(tiers) {
  const groups = [];
  tiers.forEach((tier, index) => {
    const last = groups[groups.length - 1];
    if (last && sameTier(last.tier, tier)) last.count += 1;
    else groups.push({ start: index, count: 1, tier });
  });
  return groups;
}
const renumber = (tiers) => tiers.map((tier, index) => ({ ...tier, level: index + 1 }));
export function resize(tiers, start, count, next) {
  const size = Math.min(MAX_REPEAT, Math.max(1, Math.round(next) || 1));
  const group = Array.from({ length: size }, (_, i) => (i < count ? tiers[start + i] : { ...tiers[start], id: '' }));
  return renumber([...tiers.slice(0, start), ...group, ...tiers.slice(start + count)]);
}
export const patch = (tiers, start, count, change) => tiers.map((tier, index) => (index >= start && index < start + count ? { ...tier, ...change } : tier));
export const remove = (tiers, start, count) => renumber([...tiers.slice(0, start), ...tiers.slice(start + count)]);
export const actionPatch = (tier, action) => (WITH_DURATION.includes(action) && !tier.durationSeconds ? { action, durationSeconds: DEFAULT_DURATION } : { action });

export const durationValue = (seconds) => (!seconds ? 1 : seconds % 86400 === 0 ? seconds / 86400 : seconds % 3600 === 0 ? seconds / 3600 : seconds % 60 === 0 ? seconds / 60 : seconds);
export const durationUnit = (seconds) => (!seconds ? 'h' : seconds % 86400 === 0 ? 'd' : seconds % 3600 === 0 ? 'h' : 'm');
export const UNITS = { m: 60, h: 3600, d: 86400 };
