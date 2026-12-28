// The settings of the logs (`pages/dashboard/moderation/log_settings.html`): the list
// of the sections follows the reading, and the kinds of logs follow the channel of
// their family once it is saved, without losing what is being changed there.
import { onPage } from 'kotbo/page';

onPage('[data-log-sections]', (list) => {
  const links = [...list.querySelectorAll('a')];
  const sections = links.map((link) => document.getElementById(link.hash.slice(1)));

  function markRead(id) {
    for (const link of links) {
      if (link.hash === `#${id}`) link.setAttribute('aria-current', 'location');
      else link.removeAttribute('aria-current');
    }
  }

  list.addEventListener('click', (event) => {
    const link = event.target.closest('a');
    if (!link) return;
    event.preventDefault();
    const isCalm = matchMedia('(prefers-reduced-motion: reduce)').matches;
    const id = link.hash.slice(1);
    document.getElementById(id).scrollIntoView({ behavior: isCalm ? 'auto' : 'smooth', block: 'start' });
    markRead(id);
  });

  const reading = new IntersectionObserver((entries) => {
    const seen = entries.filter((entry) => entry.isIntersecting);
    seen.sort((one, other) => one.boundingClientRect.top - other.boundingClientRect.top);
    if (seen.length) markRead(seen[0].target.id);
  }, { rootMargin: '-20% 0px -65% 0px' });
  for (const section of sections) reading.observe(section);
});

function followFamilies() {
  const channels = document.getElementById('log-channels');
  const types = document.querySelector('[data-log-types]');
  if (!types) return;
  const goesTo = new Map([...channels.querySelectorAll('[data-of-family]')].map(({ dataset }) => [dataset.ofFamily, dataset.goesTo]));
  for (const family of types.querySelectorAll('[data-family]')) {
    const channel = goesTo.get(family.getAttribute('aria-label'));
    if (channel === undefined) continue;
    for (const row of family.querySelectorAll('[data-type]')) {
      row.dataset.inherited = channel;
      row.querySelector('select').dataset.emptyHint = channel || channels.dataset.nowhere;
    }
  }
  // `type_settings.js` then says again where each one goes.
  types.dispatchEvent(new Event('change'));
}

document.addEventListener('kotbo:added', ({ target }) => {
  if (target.matches?.('#log-channels') || target.querySelector?.('#log-channels')) followFamilies();
});
