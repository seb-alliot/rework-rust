// What is written as soon as it changes (`data-submits-on-change`) shows again what is
// still written once it is refused. `swapped_forms.js` says why.
for (const type of ['htmx:responseError', 'htmx:sendError']) {
  document.addEventListener(type, ({ target }) => {
    if (target.matches('form[data-submits-on-change]')) target.reset();
  });
}
