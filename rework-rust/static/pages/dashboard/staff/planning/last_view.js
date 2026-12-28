// The view, the people and the layers of the planning are those of the last visit.
import { stored } from 'kotbo/planning-invite';

const KEPT = ['view', 'who', 'hide', 'colors', 'weekend', 'step'];

export const phone = matchMedia('(max-width: 767px)');
const viewKey = () => `kotbo.planning.${phone.matches ? 'phone.' : ''}${document.body.dataset.guild}`;

export function remember(query) {
  localStorage.setItem(viewKey(), JSON.stringify(Object.fromEntries(KEPT.filter((name) => query.has(name)).map((name) => [name, query.get(name)]))));
}

/** The address to open instead of the present one, if any: a phone shows a day
    where a screen shows a week. */
export function betterAddress() {
  const query = new URLSearchParams(location.search);
  if (!location.search) for (const [name, value] of Object.entries(stored(localStorage, viewKey()))) if (KEPT.includes(name)) query.set(name, value);
  const view = query.get('view') ?? 'week';
  if (phone.matches && ['week', 'month'].includes(view)) query.set('view', 'day');
  if (!phone.matches && view === 'day') query.set('view', 'week');
  return query.toString() === new URLSearchParams(location.search).toString() ? undefined : `${location.pathname}?${query}`;
}
