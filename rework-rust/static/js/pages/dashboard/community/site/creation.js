// Making the site by hand, as `SiteCreateWizard.svelte`, when it couldn't be composed
// from the server: the address is checked as it is typed.
import { refusalOf, slugified } from './address.js';

const wizardOf = (target) => target.closest?.('[data-site-wizard]');
// What the button says while there is no address.
const whenEmpty = new WeakMap();

function check(wizard) {
  const { slug } = wizard.elements;
  const help = wizard.querySelector('[data-slug-help]');
  const creates = wizard.querySelector('[data-creates]');
  if (!whenEmpty.has(wizard)) whenEmpty.set(wizard, creates.title);
  const refusal = slug.value ? wizard.dataset[refusalOf(slug.value)] ?? '' : '';
  help.textContent = refusal || `${wizard.dataset.base}${slug.value || '…'}`;
  help.className = refusal ? 'field__error' : 'field__hint';
  slug.setAttribute('aria-invalid', String(Boolean(refusal)));
  creates.disabled = !slug.value || Boolean(refusal);
  creates.title = refusal || (slug.value ? '' : whenEmpty.get(wizard));
}

function rewrite(target, write) {
  const wizard = wizardOf(target);
  if (!wizard || target.name !== 'slug') return;
  target.value = write(target.value);
  check(wizard);
}

document.addEventListener('input', ({ target }) => rewrite(target, (slug) => slug.toLowerCase().replace(/ +/g, '-')));
document.addEventListener('focusout', ({ target }) => rewrite(target, slugified));

const checkAll = () => document.querySelectorAll('[data-site-wizard]').forEach(check);
document.addEventListener('kotbo:replaced', checkAll);
checkAll();
