// The profile of a member: the manager's note and the resignation are refused when
// blank, the form of a resignation and the one of an API key open on their button.
// The page may be drawn again by htmx: nothing is kept of its elements.
const at = (id) => document.getElementById(id);

// A form whose field `data-needs` is blank, before anything is written.
document.addEventListener('submit', (event) => {
  const field = event.target.elements[event.target.dataset.needs];
  if (!field || field.value.trim()) return;
  event.preventDefault();
  event.stopPropagation();
  field.focus();
}, { capture: true });

/** The form of the resignation, instead of the button that asks for it. */
function openResignation(isOpen) {
  at('pf-resign').hidden = !isOpen;
  at('btn-open-resignation').hidden = isOpen;
  if (isOpen) at('resignation-reason').focus();
}

/** The form of a new key; its button then closes it. */
function openKeyForm(opener, isOpen) {
  at('pf-key-form').hidden = !isOpen;
  opener.textContent = isOpen ? opener.dataset.close : opener.dataset.open;
  opener.classList.toggle('btn-primary', !isOpen);
  opener.classList.toggle('btn-ghost', isOpen);
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('button');
  if (button?.id === 'btn-open-resignation') openResignation(true);
  else if (button?.id === 'pf-resign-cancel') {
    at('resignation-reason').value = '';
    at('pf-resign-count').textContent = '0';
    openResignation(false);
  } else if (button?.id === 'pf-key-open') {
    at('pf-new-key').hidden = true;
    openKeyForm(button, at('pf-key-form').hidden);
  }
});

document.addEventListener('input', ({ target }) => {
  if (target.id === 'resignation-reason') at('pf-resign-count').textContent = target.value.length;
});
