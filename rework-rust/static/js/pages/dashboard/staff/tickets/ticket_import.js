// Takes over the tickets another bot left (`ticket_import` of
// `components/tickets/settings.html`): the channels are read by batches, ticked,
// then imported by batches.
import { notices } from 'kotbo/notices';
import { onPage } from 'kotbo/page';
import { send } from 'kotbo/send';
import { showPart } from 'kotbo/show';

onPage('[data-import-label]', (box, signal) => {
  const dialog = box.closest('dialog');
  const part = (name) => box.querySelector(`[data-${name}]`);
  const { server } = box.dataset;
  const statuses = JSON.parse(box.dataset.statuses);
  const fill = (text, values) => text.replace(/\{(\w+)\}/g, (whole, key) => (key in values ? values[key] : whole));
  /** What the API takes at once. */
  const IMPORT_BATCH = 5;

  const categories = box.querySelector('select[name="importCategories"]');
  const postPanel = box.querySelector('[name="importPostPanel"]');
  const transcripts = box.querySelector('[name="importTranscripts"]');
  /** The categories of the analysis shown: the import must be of the same. */
  let scanned = [];
  let busy = false;
  /** Closed or left, it stops after the batch under way. */
  const isOpen = () => dialog.open && !signal.aborted;

  const ticked = () => [...part('candidates').querySelectorAll('input:checked')].map(({ value }) => value);

  function progress(text, values) {
    const shown = part('progress');
    shown.hidden = !text;
    shown.textContent = text ? fill(text, values) : '';
  }

  function setBusy(isBusy) {
    busy = isBusy;
    for (const field of box.querySelectorAll('button, input, select')) if (!field.matches('[data-imports]')) field.disabled = isBusy;
    count();
  }

  function count() {
    const all = part('candidates').querySelectorAll('input').length;
    const picked = ticked().length;
    part('count').textContent = fill(box.dataset.found, { selected: picked, count: all });
    part('all').checked = all > 0 && picked === all;
    const button = part('imports');
    button.textContent = fill(box.dataset.importLabel, { count: picked });
    button.disabled = busy || picked === 0;
  }

  function candidate({ channelId, channelName, categoryName, status, openerName, botName, confident }) {
    const item = document.createElement('li');
    const label = document.createElement('label');
    const tick = Object.assign(document.createElement('input'), { type: 'checkbox', value: channelId, checked: confident });
    const text = document.createElement('span');
    text.append(Object.assign(document.createElement('strong'), { textContent: `#${channelName}` }), Object.assign(document.createElement('small'), { textContent: [openerName, categoryName, botName].filter(Boolean).join(' · ') }));
    if (!confident) text.append(Object.assign(document.createElement('em'), { textContent: box.dataset.unsure }));
    label.append(tick, text, Object.assign(document.createElement('span'), { className: 'tki__status', textContent: statuses[status] ?? status }));
    item.append(label);
    return item;
  }

  function reset() {
    part('candidates').replaceChildren();
    part('found-box').hidden = true;
    part('none').hidden = true;
    part('unreadable-box').hidden = true;
  }

  async function scan() {
    scanned = [...categories.selectedOptions].map(({ value }) => value);
    reset();
    setBusy(true);
    const found = [];
    let unreadable = 0;
    progress(box.dataset.scanning, { done: 0, total: 0 });
    try {
      let offset = 0;
      while (offset !== null && isOpen()) {
        const page = await send('POST', `${server}/import/scan`, { categoryIds: scanned, offset });
        found.push(...page.candidates);
        unreadable += page.unreadable;
        offset = page.nextOffset;
        progress(box.dataset.scanning, { done: offset ?? page.total, total: page.total });
      }
      part('candidates').replaceChildren(...found.map(candidate));
      part('none').hidden = found.length > 0;
      part('found-box').hidden = found.length === 0;
      const warning = part('unreadable-box');
      warning.hidden = unreadable === 0;
      warning.querySelector('.callout__text').textContent = fill(box.dataset.unreadable, { count: unreadable });
    } catch ({ reason }) {
      notices.error(typeof reason === 'string' && reason ? reason : box.dataset.failed);
    } finally {
      progress('');
      setBusy(false);
    }
  }

  async function apply() {
    const ids = ticked();
    let imported = 0;
    let failed = 0;
    setBusy(true);
    progress(box.dataset.importing, { done: 0, total: ids.length });
    try {
      for (let at = 0; at < ids.length && isOpen(); at += IMPORT_BATCH) {
        const result = await send('POST', `${server}/import/apply`, { channelIds: ids.slice(at, at + IMPORT_BATCH), categoryIds: scanned, postPanel: postPanel.checked, transcripts: transcripts.checked });
        imported += result.imported;
        failed += result.failed.length;
        progress(box.dataset.importing, { done: Math.min(at + IMPORT_BATCH, ids.length), total: ids.length });
      }
      notices.success(fill(box.dataset.done, { imported, failed }));
      dialog.close();
    } catch ({ reason }) {
      // The batches already through stay imported; scanning again shows the rest.
      notices.error(typeof reason === 'string' && reason ? reason : box.dataset.failed);
    } finally {
      reset();
      progress('');
      setBusy(false);
      if (imported > 0 && !signal.aborted) showPart(location.href, '#tickets');
    }
  }

  part('scans').addEventListener('click', scan);
  part('imports').addEventListener('click', apply);
  part('all').addEventListener('change', ({ target }) => {
    for (const tick of part('candidates').querySelectorAll('input')) tick.checked = target.checked;
    count();
  });
  part('candidates').addEventListener('change', count);
  count();
});
