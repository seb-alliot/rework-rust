// The ranking of another bot: `components/member_levels/import.html`. Shows the file
// before it is sent, and says what is missing. The server answers the rest.
const MOST_CAPTURES = 8;
const LARGEST_CAPTURE = 5 * 1024 * 1024;
const WAIT = 2000;
const IS_LIST = 'json';

const formShown = () => document.getElementById('import');
const toldBy = (form) => JSON.parse(form.dataset.told);
const deedsOf = (form) => [...form.querySelectorAll('button[name="deed"]')];
const listOf = (form) => form.querySelector('#ranking-json');
const fileOf = (form) => form.querySelector('.drop-zone input');
let isBusy = false;

function say(text, isError = false) {
  const said = document.getElementById('import-said');
  said.textContent = text;
  said.hidden = !text;
  said.classList.toggle('is-bad', isError);
}

function forget() {
  say('');
  for (const id of ['import-report', 'import-refused']) document.getElementById(id).hidden = true;
}

function check() {
  const form = formShown();
  if (!form) return;
  const told = toldBy(form);
  const { source, apiKey, text } = form.elements;
  const picked = source.value;
  const captures = form.querySelector('#captures');
  const lacks = {
    read: !captures.files.length && !text.value.trim(),
    other: picked === 'file' ? !listOf(form).value.trim() : picked === 'tatsu' && !apiKey.value.trim(),
  };
  for (const button of deedsOf(form)) {
    const reason = isBusy ? told.busy : (lacks[button.value] ?? lacks.other) ? told.fill : '';
    button.title = reason;
    button.disabled = Boolean(reason);
  }
  form.querySelector('[data-runs]').hidden = picked === 'ai';
  for (const radio of source) radio.disabled = isBusy;
}

// A file: shown in the list, but sent as it is while the list isn't edited.
async function open(form, files) {
  const told = toldBy(form);
  const [file] = files;
  forget();
  if (!file) return;
  if (!file.name.endsWith('.json')) {
    fileOf(form).value = '';
    say(told.type, true);
    return;
  }
  try {
    const list = listOf(form);
    list.value = await file.text();
    fileOf(form).files = files;
    list.removeAttribute('name');
  } catch {
    say(told.unreadable, true);
  }
  check();
}

function writeList(form) {
  listOf(form).name = IS_LIST;
  fileOf(form).value = '';
}

function pickCaptures(form, captures) {
  const told = toldBy(form);
  const files = [...captures.files];
  const wrong = files.length > MOST_CAPTURES ? told.many.replace('{max}', MOST_CAPTURES)
    : files.some(({ size }) => size > LARGEST_CAPTURE) ? told.big : '';
  if (wrong) captures.value = '';
  say(wrong, true);
  form.querySelector('[data-ready]').textContent = captures.files.length ? told.ready.replace('{count}', captures.files.length) : '';
}

document.addEventListener('input', ({ target }) => {
  const form = formShown();
  if (!form || target.form !== form) return;
  if (target === listOf(form)) writeList(form);
  check();
});
document.addEventListener('change', ({ target }) => {
  const form = formShown();
  if (!form || target.form !== form) return;
  if (target.name === 'source') forget();
  if (target === fileOf(form)) open(form, target.files);
  if (target.id === 'captures') pickCaptures(form, target);
  check();
});
document.addEventListener('click', ({ target }) => {
  const form = target.closest('#import [data-clears]')?.form;
  if (!form) return;
  listOf(form).value = '';
  writeList(form);
  forget();
  check();
});
for (const type of ['dragover', 'dragleave', 'drop']) {
  document.addEventListener(type, (event) => {
    const zone = event.target.closest?.('#import .drop-zone');
    if (!zone) return;
    event.preventDefault();
    zone.classList.toggle('is-over', type === 'dragover');
    if (type === 'drop') open(formShown(), event.dataTransfer.files);
  });
}

// Once htmx read the form: a field turned off isn't sent.
document.addEventListener('htmx:beforeSend', ({ target, detail }) => {
  if (target !== formShown()) return;
  const isAgain = document.getElementById('import-said').dataset.asksAgain;
  if (!isAgain) forget();
  isBusy = true;
  check();
  const reads = target.querySelector('button[value="read"]');
  if (detail.requestConfig.parameters.deed !== 'read') return;
  reads.dataset.label = reads.textContent;
  reads.textContent = toldBy(target).reading;
});

function free() {
  isBusy = false;
  const reads = formShown()?.querySelector('button[data-label]');
  if (reads) {
    reads.textContent = reads.dataset.label;
    delete reads.dataset.label;
  }
  check();
}
for (const type of ['htmx:responseError', 'htmx:sendError']) {
  document.addEventListener(type, ({ target }) => target === formShown() && free());
}

let timer;
document.addEventListener('kotbo:leaves', () => {
  clearTimeout(timer);
  isBusy = false;
});
/** The bot still reads the ranking of the other one: asked again a little later. */
function askAgain(form, deed) {
  // Each part drawn again says so.
  clearTimeout(timer);
  timer = setTimeout(() => {
    if (!form.isConnected) return;
    free();
    form.querySelector(`button[name="deed"][value="${deed}"]`).click();
  }, WAIT);
}

document.addEventListener('kotbo:added', () => {
  const form = formShown();
  if (!form) {
    isBusy = false;
    return;
  }
  const { asksAgain } = document.getElementById('import-said').dataset;
  if (asksAgain && isBusy) askAgain(form, asksAgain);
  else if (!asksAgain) free();
});
check();
