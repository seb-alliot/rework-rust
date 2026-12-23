// `/admin/sites` (`pages/administration/community_sites.html`): the one window
// that suspends whichever site is picked.
const dialog = document.getElementById('site-suspension');
const form = dialog.querySelector('form');
const title = document.getElementById('site-suspension-title');

document.addEventListener('click', ({ target }) => {
  const { suspends, slug } = target.closest('[data-suspends]')?.dataset ?? {};
  if (!suspends) return;
  form.reset();
  form.dataset.writes = `POST /api/admin/sites/${suspends}/suspend`;
  title.textContent = title.dataset.said.replace('{slug}', slug);
  dialog.showModal();
});
form.addEventListener('kotbo:written', () => dialog.close());
