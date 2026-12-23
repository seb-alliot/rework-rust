// The forms of the server: a new one is given its first question, a closing date
// is saved once it is left, and the parts drawn again stay as they were open.
import { notices } from 'kotbo/notices';
import { send } from 'kotbo/send';

const forms = document.getElementById('custom-forms');

document.querySelector('#new-form form').addEventListener('kotbo:write', ({ target, detail }) => {
  const [{ name, description = '' }] = detail.bodies;
  const question = { id: 'field_name', type: 'short_text', label: target.dataset.firstQuestion, required: true, sectionIndex: 0 };
  detail.bodies = [{ ...detail.bodies[0], structure: { title: name, description, fields: [question] } }];
});

// Changed one figure at a time: it is only whole once the member leaves it.
document.addEventListener('focusout', async ({ target }) => {
  if (!target.matches('[data-closes-form]') || target.disabled) return;
  if (target.validity.badInput) target.value = target.defaultValue;
  if (target.value === target.defaultValue) return;
  const { value, defaultValue } = target;
  target.defaultValue = value;
  try {
    await send(...target.dataset.closesForm.split(' ', 2), { closesAt: value ? new Date(value).toISOString() : null });
    // Drawn again meanwhile, it holds the old date.
    (target.isConnected ? target : document.getElementById(target.id))?.dispatchEvent(new CustomEvent('kotbo:written', { bubbles: true, cancelable: true, detail: {} }));
  } catch ({ reason }) {
    target.value = target.defaultValue = defaultValue;
    notices.error((typeof reason === 'string' && reason) || document.body.dataset.saveFailed);
  }
});

const open = new Set();
// This event doesn't bubble.
document.addEventListener('toggle', ({ target }) => {
  if (!target.matches('.form-card__part')) return;
  if (target.open) open.add(target.id);
  else open.delete(target.id);
}, true);

// The positions of a message are in the order they are picked in.
const picked = new WeakMap();
const orderOf = (select) => [...select.selectedOptions].map(({ value }) => value);
const followOrder = (within) => {
  for (const select of within.querySelectorAll('select[name="formIds"]')) picked.set(select, orderOf(select));
};
document.addEventListener('input', ({ target }) => {
  if (!picked.has(target)) return;
  const before = picked.get(target);
  for (const option of [...target.selectedOptions]) if (!before.includes(option.value)) target.append(option);
  picked.set(target, orderOf(target));
}, true);
followOrder(forms);

// A message published again as it was changes nothing on the page.
document.addEventListener('kotbo:written', ({ target }) => target.closest('dialog')?.close());

document.addEventListener('kotbo:replaced', ({ target }) => {
  for (const id of open) {
    const part = document.getElementById(id);
    if (part) part.open = true;
  }
  followOrder(target);
  target.dispatchEvent(new Event('kotbo:added', { bubbles: true }));
});
