// Sends the form under edit: with its button, two seconds after a change, and as
// the page is left.
import { notices } from 'kotbo/notices';

const SAVED_AFTER = 2000;
/** Beyond, a browser may refuse what is sent as the page is left. */
const LARGEST_LEFT = 50_000;

/** `form`: what `builder.js` keeps, read as it is sent. `structure`: as it was saved. */
export function savedAsChanged(root, { form, structure, words, signal }) {
  let timer = 0;
  let isFailed = false;
  /** Asked with the button: what fails is then said over the page too. */
  let isSaid = false;
  const state = root.querySelector('.form-builder__state');
  const button = root.querySelector('[data-does="save"]');
  const sent = document.getElementById('form-content');

  function fillSent() {
    const { name, description, headerColor, sections, fields, theme, customCss } = form;
    const content = {
      name,
      description,
      structure: JSON.stringify({ ...structure, title: name, description, headerColor, sections, fields }),
      theme: Object.keys(theme).length ? JSON.stringify(theme) : '',
      custom_css: customCss,
    };
    for (const [key, value] of Object.entries(content)) sent.elements[key].value = value;
  }

  function setSaving(isOn) {
    button.disabled = isOn;
    button.querySelector('span').textContent = isOn ? words.fb_saving : words.fb_save;
  }

  // htmx sends one after the other, the last one winning (`hx-sync`).
  function save(isAsked) {
    clearTimeout(timer);
    timer = 0;
    isSaid = isAsked;
    setSaving(true);
    fillSent();
    sent.requestSubmit();
  }

  function whyOf({ responseText }) {
    try {
      return JSON.parse(responseText).error;
    } catch {
      return '';
    }
  }

  sent?.addEventListener('htmx:afterRequest', ({ detail: { successful, xhr } }) => {
    isFailed = !successful;
    state.textContent = isFailed ? whyOf(xhr) || document.body.dataset.saveFailed : words.fb_saved_toast;
    if (isFailed && isSaid) notices.error(state.textContent);
    state.classList.toggle('is-failed', isFailed);
    setSaving(false);
  });
  // Said above: not by `swapped_forms.js`, for what is saved by itself.
  for (const type of ['htmx:responseError', 'htmx:sendError']) sent?.addEventListener(type, (event) => event.stopPropagation());

  /** The page being left: only a request of this kind outlives it. */
  function saveLeaving() {
    clearTimeout(timer);
    timer = 0;
    const body = new FormData(sent);
    const headers = { 'X-CSRF-Token': sent.elements.csrf_token.value, 'HX-Request': 'true' };
    fetch(sent.action, { method: 'POST', body, headers, keepalive: true }).catch(() => {});
  }

  function changed() {
    clearTimeout(timer);
    state.textContent = '';
    timer = setTimeout(save, SAVED_AFTER, false);
  }

  addEventListener('beforeunload', (event) => {
    let isLarge = false;
    if (timer) {
      fillSent();
      isLarge = [...new FormData(sent).values()].join('').length > LARGEST_LEFT;
      saveLeaving();
    }
    if (isFailed || isLarge) event.preventDefault();
  }, { signal });

  return { save, changed };
}
