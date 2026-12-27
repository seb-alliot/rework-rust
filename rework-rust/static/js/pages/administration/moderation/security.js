// `/admin/security` (`pages/administration/security.html`): what is typed in its
// two forms goes out without the spaces around it, and is emptied once added.
import { onPage } from 'kotbo/page';

const trimmed = (body) => Object.fromEntries(Object.entries(body).map(([name, value]) => [name, value.trim()]));

onPage('.security-form', () => {
  for (const form of document.querySelectorAll('.security-form')) {
    // An id made of spaces isn't one.
    form.addEventListener('submit', (event) => {
      if (form.elements.userId.value.trim()) return;
      event.preventDefault();
      event.stopPropagation();
    });
    form.addEventListener('kotbo:write', ({ detail }) => { detail.bodies = detail.bodies.map(trimmed); });
    form.addEventListener('kotbo:written', () => form.reset());
  }
});
