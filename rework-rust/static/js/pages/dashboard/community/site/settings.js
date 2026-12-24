// The settings of the site: the address is checked as it is typed and changing it is
// asked first; the site is only deleted once its address is typed.
import { asks } from 'kotbo/notices';
import { refusalOf } from './address.js';

const isSettings = (form) => form?.matches('[data-settings-form]');
const isRefused = (form) => form.elements.slug.value !== form.dataset.slug && refusalOf(form.elements.slug.value) !== null;

function showSlug(form) {
  const { slug } = form.elements;
  const refused = isRefused(form);
  form.querySelector('[data-slug-hint]').textContent = form.dataset.baseUrl + slug.value;
  form.querySelector('[data-slug-hint]').hidden = refused;
  form.querySelector('[data-slug-error]').hidden = !refused;
  form.querySelector('[data-slug-note]').hidden = slug.value === form.dataset.slug;
  slug.setAttribute('aria-invalid', String(refused));
  document.querySelector('[data-saves-settings]').disabled = refused;
}

document.addEventListener('input', ({ target }) => {
  if (target.name === 'slug' && isSettings(target.form)) showSlug(target.form);
  if (target.matches('[data-deletion-word]')) document.querySelector('[data-deletes-site]').disabled = target.value !== target.dataset.deletionWord;
});

// Heard before htmx, which sends the form.
let isSure = false;
document.addEventListener('submit', async (event) => {
  const { target: form, submitter } = event;
  if (!isSettings(form)) return;
  const { slug, slugQuestion, slugLabel } = form.dataset;
  const next = form.elements.slug.value;
  if (!isRefused(form) && (isSure || next === slug)) return;
  event.preventDefault();
  event.stopPropagation();
  if (isRefused(form)) return;
  isSure = await asks(slugQuestion.replace('{old}', slug).replace('{next}', next), { confirmLabel: slugLabel });
  if (isSure) form.requestSubmit(submitter);
  isSure = false;
}, { capture: true });
