// The questions asked and pinned, which the browser keeps.

export const RECENT_KEY = 'kotbo:analytics-ask-recent';
export const PINNED_KEY = 'kotbo:analytics-ask-pinned';

export function kept(key, most) {
  try {
    const list = JSON.parse(localStorage.getItem(key) ?? '[]');
    return Array.isArray(list) ? list.filter((question) => typeof question === 'string').slice(0, most) : [];
  } catch {
    return [];
  }
}

export function keep(key, list) {
  try { localStorage.setItem(key, JSON.stringify(list)); } catch { /* storage refused: the list stays in memory */ }
}
