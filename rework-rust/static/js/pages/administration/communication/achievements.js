// `/admin/achievements` (`pages/administration/achievements.html`): an achievement
// is given once the id typed looks like one, then the name of who got it is said.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';

onPage('#award-form', (form) => {
  const { userId, note } = form.elements;
  const button = form.querySelector('button');

  function draw() {
    button.disabled = !userId.validity.valid;
    button.title = button.disabled ? button.dataset.why : '';
  }

  userId.addEventListener('input', draw);
  form.addEventListener('kotbo:write', ({ detail }) => {
    detail.bodies = detail.bodies.map((body) => ({ ...body, userId: body.userId.trim() }));
  });
  form.addEventListener('kotbo:written', ({ detail: { answer } }) => {
    const id = answer.holder.userId;
    notices.success(form.dataset.granted.replace('{name}', () => answer.profiles[id]?.username ?? id));
    userId.value = '';
    note.value = '';
    draw();
  });
  draw();
});
