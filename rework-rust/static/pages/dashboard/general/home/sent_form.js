/** Sends `form` with htmx; whether it goes through. */
export const sent = (form) => new Promise((settle) => {
  form.addEventListener('htmx:afterRequest', ({ detail }) => settle(Boolean(detail.successful)), { once: true });
  form.requestSubmit();
});
