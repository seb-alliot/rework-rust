// <input type="checkbox" data-checks-all> in a fieldset: checks or unchecks its
// other boxes, and follows them.
const boxesOf = (all) => [...all.closest('fieldset').querySelectorAll('input[type="checkbox"]:not([data-checks-all])')];

function follow(all) {
  const boxes = boxesOf(all);
  all.checked = boxes.every((box) => box.checked);
  all.indeterminate = !all.checked && boxes.some((box) => box.checked);
}

function dress(all) {
  follow(all);
  all.closest('fieldset').addEventListener('change', ({ target }) => {
    if (target === all) for (const box of boxesOf(all)) box.checked = all.checked;
    follow(all);
  });
}

document.querySelectorAll('[data-checks-all]').forEach(dress);
// A part of the page htmx replaced.
document.addEventListener('kotbo:replaced', ({ target }) => target.querySelectorAll('[data-checks-all]').forEach(dress));
