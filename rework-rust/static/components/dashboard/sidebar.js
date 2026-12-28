// Opens the menu as a drawer on a small screen, and keeps what a phone pins to it.
const sidebar = document.getElementById('sidebar');
const opener = document.querySelector('[data-opens-sidebar]');

function openSidebar(open) {
  if (sidebar.classList.contains('sidebar--open') === open) return;
  sidebar.classList.toggle('sidebar--open', open);
  opener.setAttribute('aria-expanded', String(open));
  (open ? sidebar.querySelector('.sidebar__close') : opener).focus();
}

// The menu of a phone shows the change itself (`kotbo.js`): it is only kept.
document.addEventListener('kotbo:pin', ({ detail: { id, pinned } }) => {
  const form = document.getElementById('menu-pins');
  window.htmx.ajax('POST', form.getAttribute('hx-post'), { source: form, swap: 'none', values: { page: id, pinned: String(pinned) } });
});

document.addEventListener('click', (event) => {
  if (event.target.closest('[data-opens-sidebar]')) openSidebar(true);
  else if (event.target.closest('[data-closes-sidebar]')) openSidebar(false);
});
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') openSidebar(false);
});
document.addEventListener('kotbo:leaves', () => openSidebar(false));
