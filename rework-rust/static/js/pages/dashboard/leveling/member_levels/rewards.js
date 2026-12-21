// The roles the levels give: one added or removed is shown in place, the curve
// next to them may be under edit.
const box = document.querySelector('[data-rewards]');
const form = box.querySelector('form');

const levelOf = (row) => Number(row.dataset.level);

function insert({ id, level, roleId }) {
  const row = box.querySelector('template').content.cloneNode(true).firstElementChild;
  row.dataset.level = level;
  row.querySelector('span').textContent = level;
  row.cells[1].textContent = [...form.elements.roleId.options].find((option) => option.value === roleId)?.text ?? roleId;
  row.querySelector('button').dataset.writes = `DELETE ${box.dataset.api}/${id}`;
  const next = [...box.querySelectorAll('tr[data-level]')].find((each) => levelOf(each) > level);
  (next ?? box.querySelector('.level-none')).before(row);
}

function check() {
  const { elements } = form;
  const button = form.querySelector('[type="submit"]');
  const isWrong = !elements.level.value;
  button.disabled = isWrong || !elements.roleId.value;
  button.title = isWrong ? button.dataset.needsLevel : !elements.roleId.value ? button.dataset.needsRole : '';
}

box.addEventListener('kotbo:written', (event) => {
  event.preventDefault();
  if (event.target === form) {
    insert(event.detail.answer.reward);
    form.reset();
    form.elements.roleId.dispatchEvent(new Event('change', { bubbles: true }));
    // Once the buttons are turned on again.
    setTimeout(check);
  } else {
    event.target.closest('tr').remove();
  }
  document.dispatchEvent(new Event('kotbo:reward'));
});

if (form) {
  form.addEventListener('input', check);
  form.addEventListener('change', check);
  check();
}
