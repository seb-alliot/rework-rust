// Making the site, as `Site.svelte` and `SiteCreateWizard.svelte`: Kotbo first
// composes it from the server; when that fails, the member picks an address
// and a kind of community.
import { send } from 'kotbo/send';
import { refusalOf, slugified } from './address.js';

const page = document.querySelector('[data-site]');
const { api, here } = page.dataset;

if (page.querySelector('[data-composes]')) {
  send('POST', `${api}/instant`).then(
    () => location.replace(here),
    () => location.replace(`${here}?wizard=1`),
  );
}

const wizard = page.querySelector('[data-site-wizard]');
if (wizard) {
  const slug = wizard.elements.slug;
  const help = wizard.querySelector('[data-slug-help]');
  const creates = wizard.querySelector('[data-creates]');
  const whenEmpty = creates.title;
  const check = () => {
    const refusal = slug.value ? wizard.dataset[refusalOf(slug.value)] ?? '' : '';
    help.textContent = refusal || `${wizard.dataset.base}${slug.value || '…'}`;
    help.className = refusal ? 'field__error' : 'field__hint';
    slug.setAttribute('aria-invalid', String(Boolean(refusal)));
    creates.disabled = !slug.value || Boolean(refusal);
    creates.title = refusal || (slug.value ? '' : whenEmpty);
  };
  slug.addEventListener('input', () => {
    slug.value = slug.value.toLowerCase().replace(/ +/g, '-');
    check();
  });
  slug.addEventListener('blur', () => {
    slug.value = slugified(slug.value);
    check();
  });
  check();
}
