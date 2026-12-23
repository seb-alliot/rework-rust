// The dates of a public profile, written where the browser is and in the
// language of the page: `pages/public_profile.html`.
const FORMS = {
  long: { day: '2-digit', month: 'long', year: 'numeric' },
  short: { day: 'numeric', month: 'short', year: 'numeric' },
};

for (const day of document.querySelectorAll('time[data-day]')) {
  const date = new Date(day.dateTime);
  if (!Number.isNaN(date.getTime())) day.textContent = date.toLocaleDateString(document.documentElement.lang, FORMS[day.dataset.day]);
}
