// What the cards of settings show as they are filled, beyond `dependent_fields.js`:
//   <fieldset data-with-any="a b">   shown, and sent, while one of the switches
//                                    `a` or `b` is on
//   <p data-while-none="roles">      shown while no box `roles` is ticked
const ticked = (name) => [...document.getElementsByName(name)].some((box) => box.checked);

function follow() {
  for (const part of document.querySelectorAll('[data-with-any]')) {
    const isOn = part.dataset.withAny.split(' ').some(ticked);
    part.hidden = !isOn;
    part.disabled = !isOn;
  }
  for (const note of document.querySelectorAll('[data-while-none]')) note.hidden = ticked(note.dataset.whileNone);
}

document.addEventListener('input', follow);
document.addEventListener('change', follow);
// The cards htmx put back once they are saved.
document.addEventListener('kotbo:added', follow);
follow();
