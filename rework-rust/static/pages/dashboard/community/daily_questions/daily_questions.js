// The window of a series: its date is shown, and sent, on the clock of the browser.
import { writtenIn } from 'kotbo/zoned-time';

document.addEventListener('kotbo:added', ({ target }) => {
  const form = target.querySelector('form[data-zoned-form]');
  const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  if (!form || !zone) return;
  form.elements.timezone.value = zone;
  for (const date of form.querySelectorAll('[data-instant]')) date.value = writtenIn(zone, new Date(date.dataset.instant));
});
