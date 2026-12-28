// Takes over the tickets another bot left (`components/tickets/settings/import.html`).
// The server answers batch after batch, each with the form of the next one: here, what
// is ticked is counted, and the batches stop once the window is closed.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { showPart } from 'kotbo/show';

const fill = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => (key in values ? values[key] : whole));

onPage('[data-import-label]', (box) => {
  const dialog = box.closest('dialog');
  const found = box.querySelector('[data-takes]');
  const lines = box.querySelector('#ticket-import-lines');
  const next = box.querySelector('[data-next]');
  const progress = box.querySelector('#ticket-import-progress');
  const all = box.querySelector('[data-all]');
  const button = box.querySelector('[data-imports]');

  const batch = () => next.querySelector('form');
  const ticks = () => [...lines.querySelectorAll('input')];

  function count() {
    const picked = ticks().filter(({ checked }) => checked).length;
    const total = ticks().length;
    box.querySelector('[data-count]').textContent = fill(box.dataset.found, { selected: picked, count: total });
    all.checked = total > 0 && picked === total;
    button.textContent = fill(box.dataset.importLabel, { count: picked });
    button.disabled = picked === 0;
  }

  function draw(isBusy = Boolean(batch())) {
    for (const fields of box.querySelectorAll('fieldset')) fields.disabled = isBusy;
    // While they are taken over, the lines stay in sight.
    found.hidden = !ticks().length || (isBusy && !found.dataset.isTaking);
    count();
  }

  function empty() {
    lines.replaceChildren();
    next.replaceChildren();
    progress.textContent = '';
    delete found.dataset.isTaking;
    draw(false);
  }

  /** What went through stays so: searching again shows the rest. */
  function stop() {
    const { imported = 0 } = batch()?.dataset ?? {};
    empty();
    if (Number(imported) > 0) showPart(location.href, '#tickets');
  }

  box.addEventListener('htmx:beforeRequest', (event) => {
    const form = event.target;
    if (!dialog.open) {
      event.preventDefault();
      if (!found.dataset.isTaking) {
        next.replaceChildren();
        progress.textContent = '';
        draw(false);
        return;
      }
      const { done } = form.dataset;
      stop();
      if (done) notices.success(done);
      return;
    }
    if (form.matches('[data-searches]')) {
      empty();
      progress.textContent = fill(box.dataset.scanning, { done: 0, total: 0 });
    } else if (form === found) {
      found.dataset.isTaking = '';
      progress.textContent = fill(box.dataset.importing, { done: 0, total: ticks().filter(({ checked }) => checked).length });
    }
    draw(true);
  });
  // Each batch of lines, and the end of them.
  box.addEventListener('htmx:afterSettle', () => draw());
  for (const type of ['htmx:responseError', 'htmx:sendError']) box.addEventListener(type, stop);

  box.addEventListener('kotbo:foreign-tickets-taken', ({ detail: { imported } }) => {
    dialog.close();
    empty();
    if (imported > 0) showPart(location.href, '#tickets');
  });

  all.addEventListener('change', () => {
    for (const tick of ticks()) tick.checked = all.checked;
    count();
  });
  lines.addEventListener('change', count);
  count();
});
