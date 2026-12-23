// The matches picked by hand: each entrant is put in a numbered box, and the
// boxes make the first round of the phase.
const form = document.querySelector('form[data-layout]');
const { layout: kind, missing, full, alone } = form.dataset;
const fields = [...form.querySelectorAll('select')];
const boxes = [...form.querySelector('template').content.children];
const names = boxes.map((box) => box.textContent);

for (const field of fields) {
  field.append(...boxes.map((box) => box.cloneNode(true)));
  // None when they had no box, or one that is gone.
  field.value = field.dataset.room;
}

/** The entrants of each box. */
function rooms() {
  const filled = boxes.map(() => []);
  for (const field of fields) if (field.value) filled[Number(field.value)].push(field.dataset.entrantId);
  return filled;
}

function whatIsWrong(filled) {
  if (fields.some((field) => !field.value)) return missing;
  if (kind === 'pairs' && filled.some((room) => room.length > 2)) return full;
  if (kind === 'groups' && filled.some((room) => room.length === 1)) return alone;
  return '';
}

function read() {
  const filled = rooms();
  for (const field of fields) {
    [...field.options].forEach((option, index) => { option.textContent = `${names[index]} (${filled[index].length})`; });
  }
  const wrong = whatIsWrong(filled);
  const note = form.querySelector('[role="alert"]');
  note.hidden = !wrong;
  note.textContent = wrong;
  fields[0]?.setCustomValidity(wrong);
  if (wrong) return;
  // Alone in a match, an entrant goes through; an empty one disappears.
  const layout = filled.filter((room) => room.length).map((room) => (kind === 'pairs' && room.length === 1 ? [room[0], null] : room));
  const phases = JSON.parse(form.elements.phases.value);
  phases[Number(form.dataset.index)].layout = layout;
  form.elements.phases.value = JSON.stringify(phases);
}

form.addEventListener('change', read);
read();
