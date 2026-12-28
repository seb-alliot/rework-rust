// What is written as soon as it changes (`data-submits-on-change`) shows again what is
// still written once it is refused, on these pages only, windows over them included.
// `swapped_forms.js` says why.
const PAGES = '#outgoing-webhooks, #linked-channels, #staff-server';
for (const type of ['htmx:responseError', 'htmx:sendError']) {
  document.addEventListener(type, ({ target }) => {
    if (target.matches('form[data-submits-on-change]') && document.querySelector(PAGES)) target.reset();
  });
}
