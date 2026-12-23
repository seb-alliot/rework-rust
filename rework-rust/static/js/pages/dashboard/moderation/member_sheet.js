// The timeline of a member: « Afficher plus » adds the events before those
// shown under them, a month begun above going on. Without it, the link opens
// them alone. The months are those of the browser, as the dates.
import { monthOf, writeDates } from 'kotbo/dates';

const timeline = document.querySelector('[data-timeline]');

/** The timeline that starts where `link` leads; `null` when it can't be read. */
async function readFrom(link) {
  const address = new URL(link.href);
  address.searchParams.set('part', '1');
  const answer = await fetch(address).catch(() => null);
  if (!answer?.ok) return null;
  const page = new DOMParser().parseFromString(await answer.text(), 'text/html');
  return page.querySelector('[data-timeline]');
}

/** The events of `months`, by the month where the browser is. */
function regroup(months) {
  const byMonth = new Map();
  for (const event of months.flatMap((month) => [...month.querySelectorAll('.member-event')])) {
    const { key, name } = monthOf(new Date(event.querySelector('time').dateTime));
    if (!byMonth.has(key)) {
      const month = months[0].cloneNode(true);
      month.dataset.month = key;
      month.querySelector('h3').textContent = name;
      month.querySelector('ol').replaceChildren();
      byMonth.set(key, month);
    }
    byMonth.get(key).querySelector('ol').append(event);
  }
  return [...byMonth.values()];
}

/** Draws again every month of the timeline, `earlier` after them. */
function draw(earlier) {
  const months = [timeline, earlier].flatMap((part) => (part ? [...part.querySelectorAll('[data-month]')] : []));
  const more = (earlier ?? timeline).querySelector('.member-timeline__more');
  if (months.length) timeline.replaceChildren(...regroup(months), ...(more ? [more] : []));
}

if (timeline) draw();

timeline?.addEventListener('click', async (event) => {
  const link = event.target.closest('a[data-loads-more]');
  if (!link || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  if (link.getAttribute('aria-busy') === 'true') return;
  link.setAttribute('aria-busy', 'true');
  const earlier = await readFrom(link);
  if (earlier) {
    writeDates(earlier);
    draw(earlier);
  } else {
    link.removeAttribute('aria-busy');
    link.textContent = link.dataset.fails;
  }
});
