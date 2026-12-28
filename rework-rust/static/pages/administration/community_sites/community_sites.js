// `/admin/sites` (`pages/administration/community_sites.html`): the one window
// that suspends whichever site is picked.
import { onPage } from 'kotbo/page';

onPage('#site-suspension', (dialog, signal) => {
  const form = dialog.querySelector('form');
  const title = document.getElementById('site-suspension-title');

  document.addEventListener('click', ({ target }) => {
    const { suspends, slug } = target.closest('[data-suspends]')?.dataset ?? {};
    if (!suspends) return;
    form.reset();
    form.querySelector('[type="submit"]').setAttribute('formaction', `/admin/sites/${suspends}/suspend`);
    title.textContent = title.dataset.said.replace('{slug}', slug);
    dialog.showModal();
  }, { signal });
});
