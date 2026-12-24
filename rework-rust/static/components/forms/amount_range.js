// The slider of `forms/amount_range.html`. It moves by round amounts, closer
// together at the bottom: 10, 15, 20… 1 000, 1 500… Its band moves both ends.
const MOST_EVEN_STEPS = 50;
const ROUND = [1, 1.5, 2, 2.5, 3, 4, 5, 6, 7.5];

function stepsBetween(least, most) {
  if (most - least < MOST_EVEN_STEPS) return Array.from({ length: most - least + 1 }, (_, index) => least + index);
  const steps = new Set([least, most]);
  for (let decade = 1; decade <= most; decade *= 10) {
    for (const times of ROUND) {
      const step = Math.round(decade * times);
      if (step > least && step < most) steps.add(step);
    }
  }
  return [...steps].sort((a, b) => a - b);
}

/** Amounts are compared by their ratio, as the steps grow. */
function nearest(steps, amount) {
  if (!(amount > steps[0])) return 0;
  const gap = (step) => Math.abs(Math.log(step / amount));
  return steps.reduce((best, step, index) => (gap(step) < gap(steps[best]) ? index : best), 0);
}

function dress(range) {
  const steps = stepsBetween(Number(range.dataset.least), Number(range.dataset.most));
  const last = steps.length - 1;
  const handles = [...range.querySelectorAll('input')];
  const band = range.querySelector('button');
  const fields = handles.map((handle) => range.closest('form').elements[handle.dataset.bound]);

  const draw = () => {
    handles.forEach((handle, index) => {
      handle.value = nearest(steps, Number(fields[index].value));
      handle.setAttribute('aria-valuetext', Number(fields[index].value).toLocaleString(document.documentElement.lang));
    });
    const [from, to] = handles.map(({ value }) => value / last);
    range.style.setProperty('--from', from);
    range.style.setProperty('--to', Math.max(from, to));
    // Both at the end: the first one must still be reachable.
    handles[0].style.zIndex = from > 0.5 ? 1 : '';
  };
  const write = (index, step) => {
    if (Number(fields[index].value) === steps[step]) return;
    fields[index].value = steps[step];
    fields[index].dispatchEvent(new Event('input', { bubbles: true }));
  };
  const move = (from, to, by) => {
    const kept = Math.min(Math.max(by, -from), last - to);
    write(0, from + kept);
    write(1, to + kept);
  };
  const placeOfBoth = () => handles.map(({ value }) => Number(value));

  for (const handle of handles) Object.assign(handle, { min: 0, max: last, step: 1 });
  handles.forEach((handle, index) => handle.addEventListener('input', () => {
    const step = Number(handle.value);
    // One end pushes the other.
    if (index === 0 && step > nearest(steps, Number(fields[1].value))) write(1, step);
    if (index === 1 && step < nearest(steps, Number(fields[0].value))) write(0, step);
    write(index, step);
    draw();
  }));
  band.addEventListener('keydown', (event) => {
    const by = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 }[event.key];
    if (!by) return;
    event.preventDefault();
    move(...placeOfBoth(), by);
  });
  band.addEventListener('pointerdown', (down) => {
    const [from, to] = placeOfBoth();
    band.setPointerCapture(down.pointerId);
    const follow = ({ clientX }) => move(from, to, Math.round((clientX - down.clientX) / range.clientWidth * last));
    band.addEventListener('pointermove', follow);
    band.addEventListener('lostpointercapture', () => band.removeEventListener('pointermove', follow), { once: true });
  });
  for (const field of fields) field.addEventListener('input', draw);
  range.hidden = false;
  draw();
}

// One already dressed isn't hidden any more.
const dressAll = (within) => within.querySelectorAll('[data-amount-range][hidden]').forEach(dress);
dressAll(document);
// A part drawn again by the server.
document.addEventListener('kotbo:added', ({ target }) => dressAll(target));
