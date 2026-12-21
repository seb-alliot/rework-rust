// The ranking of another bot: `components/member_levels/import.html`. Read from a
// file, from captures, or by the bot at the other bot's.
import { send } from 'kotbo/send';

const box = document.querySelector('.level-import');
const form = document.getElementById('import');
const { api } = box.dataset;
const told = JSON.parse(box.dataset.told);
const MOST_CAPTURES = 8;
const LARGEST_CAPTURE = 5 * 1024 * 1024;
const WAIT = 2000;
const number = (value) => (value ?? 0).toLocaleString(document.documentElement.lang);

const json = document.getElementById('ranking-json');
const captures = document.getElementById('captures');
const said = form.querySelector('[data-said]');
const [reads, clears] = [form.querySelector('[data-reads]'), form.querySelector('[data-clears]')];
const imports = [...form.querySelectorAll('[data-imports]')];
const drop = form.querySelector('.drop-zone');
const [report, refused] = [box.querySelector('[data-report]'), box.querySelector('[data-refused]')];
let isBusy = false;

const source = () => form.elements.source.value;

function say(text, isError = false) {
  said.textContent = text;
  said.hidden = !text;
  said.classList.toggle('is-bad', isError);
}

function forget() {
  say('');
  report.hidden = refused.hidden = true;
}

function check() {
  const picked = source();
  const lacks = picked === 'file' ? !json.value.trim() : picked === 'tatsu' && !form.elements.apiKey.value.trim();
  const reason = (isEmpty) => (isBusy ? told.busy : isEmpty ? told.fill : '');
  for (const button of imports) button.disabled = Boolean(button.title = reason(lacks));
  reads.disabled = Boolean(reads.title = reason(!captures.files.length && !form.elements.text.value.trim()));
  form.querySelector('[data-runs]').hidden = picked === 'ai';
  for (const radio of form.elements.source) radio.disabled = isBusy;
}

async function busy(work) {
  isBusy = true;
  check();
  try {
    await work();
  } catch ({ explained, reason }) {
    say(explained || reason || told.failed, true);
  }
  isBusy = false;
  check();
}

form.addEventListener('submit', (event) => event.preventDefault());
form.addEventListener('input', check);
form.addEventListener('change', ({ target }) => {
  if (target.name === 'source') forget();
  check();
});
clears.addEventListener('click', () => {
  json.value = '';
  forget();
  check();
});

// A file

async function read(file) {
  forget();
  if (!file) return;
  if (!file.name.endsWith('.json')) return say(told.type, true);
  try {
    json.value = await file.text();
  } catch {
    say(told.unreadable, true);
  }
  check();
}
drop.querySelector('input').addEventListener('change', ({ target }) => {
  read(target.files[0]);
  // The same file may be picked again.
  target.value = '';
});
for (const type of ['dragover', 'dragleave', 'drop']) {
  drop.addEventListener(type, (event) => {
    event.preventDefault();
    drop.classList.toggle('is-over', type === 'dragover');
    if (type === 'drop') read(event.dataTransfer.files[0]);
  });
}

// Captures

captures.addEventListener('change', () => {
  const files = [...captures.files];
  const wrong = files.length > MOST_CAPTURES ? told.many.replace('{max}', MOST_CAPTURES) : files.some(({ size }) => size > LARGEST_CAPTURE) ? told.big : '';
  if (wrong) captures.value = '';
  say(wrong, true);
  form.querySelector('[data-ready]').textContent = captures.files.length ? told.ready.replace('{count}', captures.files.length) : '';
});

const encoded = (file) => new Promise((resolve, reject) => {
  const reader = new FileReader();
  reader.onload = () => resolve({ mediaType: file.type, data: reader.result.split(',')[1] ?? '' });
  reader.onerror = () => reject(Object.assign(new Error('capture'), { explained: told.unreadable }));
  reader.readAsDataURL(file);
});

reads.addEventListener('click', () => busy(async () => {
  const label = reads.textContent;
  forget();
  reads.textContent = told.reading;
  try {
    const images = await Promise.all([...captures.files].map(encoded));
    const answer = await send('POST', `${api}/import/extract`, { text: form.elements.text.value.trim() || undefined, images });
    if (!answer?.rows?.length) return say(told.nobody, true);
    // Read again by the member before anything is written.
    json.value = JSON.stringify(answer.rows, null, 2);
    const file = form.querySelector('[name="source"][value="file"]');
    file.checked = true;
    file.dispatchEvent(new Event('change', { bubbles: true }));
    say(told.read);
  } finally {
    reads.textContent = label;
  }
}));

// The import

function rows() {
  if (!json.value.trim()) return say(told.empty, true);
  let list;
  try {
    list = JSON.parse(json.value);
  } catch ({ message }) {
    return say(told.json.replace('{message}', () => message), true);
  }
  return Array.isArray(list) ? list : say(told.list, true);
}

function show(result) {
  const { dryRun, failedCount, failedMembers, levelChangeCount } = result;
  report.hidden = false;
  report.querySelector('h2').textContent = dryRun ? told.tried_title : told.done_title;
  report.querySelector('[data-imported-label]').textContent = dryRun ? told.matched : told.success;
  report.querySelector('[data-dry]').hidden = !dryRun;
  report.querySelector('dl').hidden = levelChangeCount === undefined;
  for (const place of report.querySelectorAll('[data-count]')) place.textContent = number(result[place.dataset.count]);
  report.querySelector('[data-hides-none]').hidden = !result.leftCount;
  refused.hidden = !failedCount;
  refused.querySelector('h2').textContent = told.refused.replace('{count}', number(failedCount));
  refused.querySelector('tbody').replaceChildren(...failedMembers.map(({ username, display_name: name, reason }) => {
    const row = document.createElement('tr');
    for (const text of [username || '-', name || '-', reason]) row.insertCell().textContent = text;
    return row;
  }));
}

/** The count of the tab of the ranking. */
async function count() {
  const answer = await fetch(api).then((response) => (response.ok ? response.json() : null)).catch(() => null);
  const place = document.querySelector('.tabs__count');
  if (place && answer?.stats) place.textContent = number(answer.stats.memberCount);
}

for (const button of imports) {
  button.addEventListener('click', () => {
    forget();
    const isDry = button.dataset.imports === 'dry';
    const other = source() === 'file' ? undefined : source();
    const body = other ? { apiKey: other === 'tatsu' ? form.elements.apiKey.value.trim() : undefined } : rows();
    if (!body) return;
    const query = new URLSearchParams({ ...(isDry && { dry_run: '1' }), ...(other && { source: other }) }).toString();
    busy(async () => {
      let result;
      // The bot answers `pending` while it reads the other bot's ranking.
      for (;;) {
        result = await send('POST', `${api}/import${query && `?${query}`}`, body);
        if (!result?.pending) break;
        say(told.fetching.replace('{count}', number(result.fetched)));
        await new Promise((resolve) => { setTimeout(resolve, WAIT); });
      }
      if (!result) return say(told.failed, true);
      show(result);
      say(isDry ? told.tried : told.done);
      if (!isDry) await count();
    });
  });
}
check();
