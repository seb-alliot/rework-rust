// `/transcripts/{id}` (`pages/transcript.html`): the page follows the theme,
// the days and times are written where the browser is, the deleted messages
// are marked, and a long record is shown a slice at a time.
import { filled, made } from 'kotbo/public-look';

/** Messages added by each slice: a large channel is shown without freezing the page. */
const SLICE = 200;

const page = document.querySelector('.transcript-page');
const said = JSON.parse(page.dataset.said);
const lang = document.documentElement.lang;
const isLight = document.documentElement.classList.contains('light');
page.classList.toggle('transcript-page--light', isLight);

const record = page.querySelector('[data-transcript]');
if (record) {
  const scope = record.closest('.discord-scope');
  scope.classList.toggle('discord-scope--light', isLight);
  scope.classList.toggle('discord-scope--dark', !isLight);

  const items = [...record.querySelectorAll('.discord-conversation__item')];
  const deleted = new Set(JSON.parse(record.dataset.deleted));
  const dayOf = new Intl.DateTimeFormat(lang, { day: 'numeric', month: 'long', year: 'numeric' });
  const timeOf = new Intl.DateTimeFormat(lang, { dateStyle: 'short', timeStyle: 'short' });
  let lastDay = '';
  for (const item of items) {
    const time = item.querySelector('.discord-message__header .discord-message__time');
    const at = time ? new Date(time.dateTime) : null;
    const separator = item.querySelector('.discord-conversation__day');
    if (at && !Number.isNaN(at.getTime())) {
      time.textContent = timeOf.format(at);
      time.title = at.toLocaleString(lang);
      const day = dayOf.format(at);
      if (separator) {
        separator.hidden = day === lastDay;
        separator.querySelector('time').textContent = day;
      }
      lastDay = day;
    }
    if (deleted.has(item.dataset.message)) {
      item.querySelector('.discord-message__header .discord-message__author')?.append(' ', made('span', { class: 'discord-message__bot transcript-deleted' }, said.sev_deleted_badge));
    }
  }

  const generated = new Date(record.dataset.generated);
  record.querySelector('[data-transcript-summary]').textContent = filled(said.d7_ts_summary, {
    count: record.dataset.count,
    date: Number.isNaN(generated.getTime()) ? '' : dayOf.format(generated),
  });

  const more = record.querySelector('[data-transcript-more]');
  let shown = 0;
  const showMore = () => {
    shown = Math.min(items.length, shown + SLICE);
    items.forEach((item, index) => { item.hidden = index >= shown; });
    const left = items.length - shown;
    more.hidden = left === 0;
    more.querySelector('button').textContent = filled(said.d7_ts_show_more, { count: Math.min(SLICE, left) });
  };
  showMore();
  more.querySelector('button').addEventListener('click', showMore);
  // The next slice comes when the end of the list gets near.
  new IntersectionObserver((entries) => {
    if (!more.hidden && entries.some((entry) => entry.isIntersecting)) showMore();
  }, { root: scope, rootMargin: '800px' }).observe(more);
}
