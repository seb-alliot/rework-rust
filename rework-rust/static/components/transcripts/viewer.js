// The forms of `components/transcripts/{creation,viewer,share,list}.html`: their times,
// written where the browser is and sent with its zone; a period that ends before it
// starts, refused; the entry a copy is made around; the title a copy takes.
const HOUR = 3_600_000;
const SUMMARY_LENGTH = 80;

function written(date) {
  const shifted = new Date(date.getTime() - date.getTimezoneOffset() * 60_000);
  return shifted.toISOString().slice(0, 16);
}

function fillZone(form) {
  form.elements.zone.value = Intl.DateTimeFormat().resolvedOptions().timeZone;
}

/* A period. */
function isRefused(form) {
  const { from, to, mode, anchor } = form.elements;
  if (mode?.value === 'anchor') return !anchor.value;
  return !from.value || !to.value || new Date(from.value) >= new Date(to.value);
}

function followWindow(form) {
  const { from, to } = form.elements;
  const refused = isRefused(form);
  const hasSource = !form.querySelector('[name="sources"]') || form.querySelector('[name="sources"]:checked');
  const button = form.querySelector('[data-needs-window]') ?? document.querySelector(`button[type="submit"][form="${form.id}"]`);
  button.disabled = refused || !hasSource;
  const error = form.querySelector('[data-window-error]');
  if (error) error.hidden = !(refused && from.value && to.value);
  const purged = form.querySelector('[data-reaches-purged]');
  if (purged) purged.hidden = !(form.dataset.purgedBefore && from.value && new Date(from.value) < new Date(form.dataset.purgedBefore));
}

function fillWindow(form) {
  fillZone(form);
  for (const time of form.querySelectorAll('[data-instant]')) {
    const { instant, hoursAgo } = time.dataset;
    if (instant) time.value = written(new Date(instant));
    else if (hoursAgo) time.value = written(new Date(Date.now() - hoursAgo * HOUR));
  }
  followWindow(form);
}

/* The member the caller proposes. */
function fillMember(box) {
  const [name, id] = box.querySelectorAll('input');
  name.value = box.dataset.memberName;
  id.value = box.dataset.memberId;
  box.querySelector('.member-search__clear').hidden = false;
}

/* The entry a copy is made around: picked in the list, it turns the panel to it, unless
   the mode was chosen by hand. */
function followAnchor(form, picked) {
  const { anchor, mode } = form.elements;
  anchor.value = picked?.id ?? '';
  const said = form.querySelector('[data-anchor]');
  said.textContent = picked ? said.dataset.anchor.replace('{summary}', picked.summary.slice(0, SUMMARY_LENGTH)) : said.dataset.noAnchor;
  form.querySelector('[data-clears-anchor]').hidden = !picked;
  if (form.dataset.isModeChosen === undefined) {
    const wanted = [...mode].find(({ value }) => value === (picked ? 'anchor' : 'window'));
    wanted.checked = true;
    wanted.dispatchEvent(new Event('change', { bubbles: true }));
  }
  followWindow(form);
}

/* The title and the note of a copy. */
function followEdit(form) {
  const { title, notes } = form.elements;
  form.querySelector('[type="submit"]').disabled = title.value === title.defaultValue && notes.value === notes.defaultValue;
}

/* The filters of the list. */
function followFilters(form) {
  const { q, kind, from, to } = form.elements;
  const areSet = Boolean(kind.value || from.value || to.value);
  form.querySelector('[data-is-filtered]').hidden = !areSet;
  form.querySelector('[data-resets-filters]').hidden = !areSet && !q.value.trim();
}

const FORMS = [
  ['[data-transcript-window]', followWindow],
  ['[data-transcript-edit]', followEdit],
  ['[data-transcript-filters]', followFilters],
  ['[data-transcript-post]', (form) => { form.querySelector('[type="submit"]').disabled = !form.elements.channel.value; }],
];
for (const type of ['input', 'change']) {
  document.addEventListener(type, ({ target, isTrusted }) => {
    const { form } = target;
    if (!form) return;
    if (isTrusted && target.name === 'mode' && form.matches('[data-transcript-copy]')) form.dataset.isModeChosen = '';
    for (const [selector, follow] of FORMS) if (form.matches(selector)) follow(form);
  });
}

document.addEventListener('click', ({ target }) => {
  if (target.closest('[data-clears-anchor]')) document.dispatchEvent(new CustomEvent('transcript:anchor'));
  const turn = target.closest('[data-turns-filters]');
  if (turn) turn.setAttribute('aria-expanded', turn.getAttribute('aria-expanded') !== 'true');
  const form = target.closest('[data-resets-filters]')?.form;
  if (!form) return;
  form.reset();
  fillZone(form);
  followFilters(form);
  form.dispatchEvent(new Event('kotbo:reset'));
});

document.addEventListener('transcript:anchor', ({ detail }) => {
  const form = document.querySelector('[data-transcript-copy]');
  if (form) followAnchor(form, detail);
});

document.addEventListener('kotbo:saved', ({ target }) => {
  if (!target.matches('[data-transcript-edit]')) return;
  document.getElementById('transcript-dialog-title').textContent = target.elements.title.value.trim() || target.dataset.transcriptEdit;
});

function startAll(within) {
  within.querySelectorAll('[data-transcript-window]').forEach(fillWindow);
  within.querySelectorAll('[data-member-id]').forEach(fillMember);
  within.querySelectorAll('[data-transcript-filters]').forEach(fillZone);
}
startAll(document);
document.addEventListener('kotbo:added', ({ target }) => startAll(target));
