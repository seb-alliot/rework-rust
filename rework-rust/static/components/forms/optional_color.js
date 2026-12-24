// The browser's color field always holds a color: the hidden field beside it
// holds the picked one, or nothing. A script that fills the form itself then
// sends it `kotbo:filled`.
const partsOf = (field) => ['[type="color"]', '[type="hidden"]', 'button'].map((part) => field.querySelector(part));

function show(field) {
  const [color, picked, reset] = partsOf(field);
  color.value = picked.value || field.dataset.usual;
  reset.hidden = !picked.value;
}

function dress(field) {
  const [color, picked, reset] = partsOf(field);
  color.addEventListener('input', () => {
    picked.value = color.value;
    reset.hidden = false;
  });
  reset.addEventListener('click', () => {
    picked.value = '';
    show(field);
    color.focus();
    field.dispatchEvent(new Event('change', { bubbles: true }));
  });
}
document.querySelectorAll('.optional-color').forEach(dress);
// A form htmx replaced.
document.addEventListener('kotbo:replaced', ({ target }) => target.querySelectorAll('.optional-color').forEach(dress));
document.addEventListener('kotbo:filled', ({ target }) => target.querySelectorAll('.optional-color').forEach(show));
