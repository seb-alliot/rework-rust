// The checklist of a card and its labels, as its `draft` holds them: they are no fields
// of the form, which sends them whole.
const MOST_LABELS = 10;
const LABEL_LENGTH = 30;
const MOST_CHECKS = 50;

function countChecks({ checklist }) {
  const total = checklist.length;
  const done = checklist.filter((entry) => entry.done).length;
  document.getElementById('dl-checks-count').textContent = total ? ` · ${done}/${total}` : '';
  const bar = document.getElementById('dl-checks-bar');
  bar.hidden = !total;
  bar.firstElementChild.style.width = total ? `${(done / total) * 100}%` : '0';
}

/** `onChange`: once the member changed one. */
export function drawChecks(draft, onChange) {
  const model = document.getElementById('dl-check-row').content.firstElementChild;
  const rows = draft.checklist.map((entry) => {
    const row = model.cloneNode(true);
    const [box, text, remove] = [row.querySelector('input'), row.querySelector('.dl-check__text'), row.querySelector('button')];
    box.checked = Boolean(entry.done);
    box.setAttribute('aria-label', entry.text);
    text.textContent = entry.text;
    text.classList.toggle('dl-check__text--done', box.checked);
    box.addEventListener('change', () => {
      entry.done = box.checked;
      text.classList.toggle('dl-check__text--done', box.checked);
      countChecks(draft);
      onChange();
    });
    remove?.setAttribute('aria-label', remove.dataset.label.replace('{text}', () => entry.text));
    remove?.addEventListener('click', () => {
      draft.checklist = draft.checklist.filter((other) => other !== entry);
      drawChecks(draft, onChange);
      onChange();
    });
    return row;
  });
  document.getElementById('dl-checks').replaceChildren(...rows);
  countChecks(draft);
}

/** The hue of a label's dot, drawn from its letters as the server does. */
function hueOf(label) {
  let hash = 0;
  for (const letter of label) hash = (hash * 31 + letter.charCodeAt(0)) % 360;
  return hash;
}

/** The same for the labels. */
export function drawLabels(draft, onChange) {
  const model = document.getElementById('dl-label-chip').content.firstElementChild;
  const chips = draft.labels.map((label) => {
    const chip = model.cloneNode(true);
    const remove = chip.querySelector('button');
    chip.querySelector('.dl-dot').style.background = `hsl(${hueOf(label)} 65% 50%)`;
    chip.querySelector('.dl-chip__name').textContent = label;
    remove?.setAttribute('aria-label', remove.dataset.label.replace('{label}', () => label));
    remove?.addEventListener('click', () => {
      draft.labels = draft.labels.filter((other) => other !== label);
      drawLabels(draft, onChange);
      onChange();
    });
    return chip;
  });
  document.getElementById('dl-labels').replaceChildren(...chips);
}

/** What Enter adds to `draft` from a field under one of its lists. */
export function addOnEnter(event, draft, onChange) {
  const { target } = event;
  if (event.key !== 'Enter' || !['dl-new-check', 'dl-new-label'].includes(target.id)) return;
  event.preventDefault();
  if (target.id === 'dl-new-check') {
    const text = target.value.trim();
    if (text && draft.checklist.length < MOST_CHECKS) draft.checklist.push({ id: crypto.randomUUID().slice(0, 12), text, done: false });
    drawChecks(draft, onChange);
  } else {
    const label = target.value.trim().slice(0, LABEL_LENGTH);
    if (label && !draft.labels.includes(label) && draft.labels.length < MOST_LABELS) draft.labels.push(label);
    drawLabels(draft, onChange);
  }
  target.value = '';
  onChange();
}
