// What the cards of settings show as they are filled, beyond `dependent_fields.js`:
//   <fieldset data-with-any="a b">   shown, and sent, while one of the switches
//                                    `a` or `b` is on
//   <p data-while-none="roles">      shown while no box `roles` is ticked
// And what they send:
//   <fieldset data-unlisted="name">  `name` is the list of the boxes left unticked
//   <textarea data-lowercase>        its lines are sent in small letters
//   [data-text-list]                 its items are sent as a list, even empty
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
follow();

// `kotbo:write` doesn't bubble: each form of cards listens.
const forms = new Set([...document.querySelectorAll('.sc-rows')].map((rows) => rows.closest('form')).filter(Boolean));
for (const form of forms) form.addEventListener('kotbo:write', ({ target, detail }) => {
  const [body] = detail.bodies;
  for (const part of target.querySelectorAll('[data-unlisted]:not(:disabled)')) {
    body[part.dataset.unlisted] = [...part.querySelectorAll('input[type=checkbox]')].filter((box) => !box.checked).map((box) => box.value);
  }
  for (const field of target.querySelectorAll('textarea[data-lowercase]:not(:disabled)')) {
    if (Array.isArray(body[field.name])) body[field.name] = body[field.name].map((line) => line.toLowerCase());
  }
  for (const list of target.querySelectorAll('[data-text-list]')) {
    const items = [...list.querySelectorAll('li input[type=hidden]')].filter((input) => !input.disabled);
    const name = items[0]?.name ?? list.querySelector('template')?.content.querySelector('input')?.name;
    if (name && !list.closest(':disabled')) body[name] = items.map((input) => input.value);
  }
});
