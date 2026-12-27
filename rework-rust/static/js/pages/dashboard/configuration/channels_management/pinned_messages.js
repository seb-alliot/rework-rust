// The pinned messages: their end is sent on the clock of the browser, and their color
// picked in the shared window.
import 'kotbo/color-picker';

document.addEventListener('htmx:configRequest', ({ target, detail: { parameters } }) => {
  if (target.matches?.('form[data-sends-zone]')) parameters.timezone = Intl.DateTimeFormat().resolvedOptions().timeZone;
});
