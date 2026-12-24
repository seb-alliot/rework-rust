// The matches picked by hand: each entrant is put in a numbered box, and the
// boxes make the first round of the phase.
function start(form) {
  const { layout: kind, missing, full, alone } = form.dataset;
  const fields = [...form.querySelectorAll('select')];
  const boxes = [...form.querySelector('template').content.children];
  const names = boxes.map((box) => box.textContent);

  for (const field of fields) {
    field.append(...boxes.map((box) => box.cloneNode(true)));
    // None when they had no box, or one that is gone.
    field.value = field.dataset.room;
  }

  /** How many entrants each box has. */
  function counts() {
    const filled = boxes.map(() => 0);
    for (const field of fields) if (field.value) filled[Number(field.value)] += 1;
    return filled;
  }

  function whatIsWrong(filled) {
    if (fields.some((field) => !field.value)) return missing;
    if (kind === 'pairs' && filled.some((count) => count > 2)) return full;
    if (kind === 'groups' && filled.some((count) => count === 1)) return alone;
    return '';
  }

  function read() {
    const filled = counts();
    for (const field of fields) {
      [...field.options].forEach((option, index) => { option.textContent = `${names[index]} (${filled[index]})`; });
    }
    const wrong = whatIsWrong(filled);
    const note = form.querySelector('[role="alert"]');
    note.hidden = !wrong;
    note.textContent = wrong;
    fields[0]?.setCustomValidity(wrong);
  }

  form.addEventListener('change', read);
  read();
}

const startAll = (within) => within.querySelectorAll('form[data-layout]').forEach(start);
startAll(document);
// A part of the page drawn again.
document.addEventListener('kotbo:replaced', ({ target }) => startAll(target));
