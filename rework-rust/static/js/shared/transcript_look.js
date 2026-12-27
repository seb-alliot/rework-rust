// The messages of a transcript outside the dashboard: in the theme of the page, their
// days and times written where the browser is.
const lang = document.documentElement.lang;
export const isLight = document.documentElement.classList.contains('light');
export const dayOf = new Intl.DateTimeFormat(lang, { day: 'numeric', month: 'long', year: 'numeric' });
const timeOf = new Intl.DateTimeFormat(lang, { dateStyle: 'short', timeStyle: 'short' });

/** `scope`: the `.discord-scope` around a `discord_conversation`. */
export function showWhereWeAre(scope) {
  scope.classList.toggle('discord-scope--light', isLight);
  scope.classList.toggle('discord-scope--dark', !isLight);
  let lastDay = '';
  for (const item of scope.querySelectorAll('.discord-conversation__item')) {
    const time = item.querySelector('.discord-message__header .discord-message__time');
    const at = time ? new Date(time.dateTime) : null;
    if (!at || Number.isNaN(at.getTime())) continue;
    time.textContent = timeOf.format(at);
    time.title = at.toLocaleString(lang);
    const day = dayOf.format(at);
    const separator = item.querySelector('.discord-conversation__day');
    if (separator) {
      separator.hidden = day === lastDay;
      separator.querySelector('time').textContent = day;
    }
    lastDay = day;
  }
}
