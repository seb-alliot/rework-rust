// The proofs of a report: their links, one by line, and what adds some. The server keeps
// the file sent and lists the transcripts (`pages/dashboard/security/sanctions/evidence/`);
// the links it answers are written here, in the report, which is only sent later.
//   kotbo:proofs   with `{ links }`, on the form or the window that asked
import { notices } from 'kotbo/notices';

const LARGEST_FILE = 10 * 1024 * 1024;
const FILES = '/sanction-evidence/';

const theForm = () => document.getElementById('sc-report-form');
const inputs = (form) => [...form.querySelectorAll('input[name="evidenceLinks"]')];
const isWeb = (link) => /^https?:\/\//i.test(link);

/** The links written that lead somewhere. */
export const webLinks = (form) => inputs(form).map((input) => input.value.trim()).filter(isWeb);

/** One link has to be there: the first field says so. */
export function followLinks(form) {
  inputs(form)[0]?.setCustomValidity(webLinks(form).length ? '' : form.dataset.addProof);
}

function addLink(form, value = '') {
  const row = form.querySelector('template[data-evidence-row]').content.firstElementChild.cloneNode(true);
  const input = row.querySelector('input');
  input.value = value;
  form.querySelector('[data-evidence-list]').append(row);
  return input;
}

/** Adds `links` after those already written, the empty ones left out. */
function addLinks(form, links) {
  for (const input of inputs(form)) if (!input.value.trim()) input.closest('.sc-links__row').remove();
  for (const link of links) addLink(form, new URL(link, location.origin).href);
  followLinks(form);
}

function dropLink(form, row) {
  const input = row.querySelector('input');
  const file = input.value.startsWith(location.origin + FILES) && input.value.slice((location.origin + FILES).length);
  if (file) {
    // A file sent here is deleted with its link: it would take space for nothing.
    const sender = document.getElementById('sc-evidence-removal');
    const address = `${document.getElementById('sc-evidence-upload').getAttribute('hx-post')}/${encodeURIComponent(file)}/remove`;
    window.htmx.ajax('POST', address, { source: sender, target: sender, swap: 'none' });
  }
  if (inputs(form).length > 1) row.remove();
  else input.value = '';
  followLinks(form);
}

document.addEventListener('input', ({ target }) => {
  if (target.matches('#sc-report-form input[name="evidenceLinks"]')) followLinks(target.form);
});
document.addEventListener('kotbo:proofs', ({ detail }) => theForm() && addLinks(theForm(), detail.links));

document.addEventListener('click', ({ target }) => {
  const form = theForm();
  if (!form) return;
  const drops = target.closest('[data-drops-link]');
  if (drops) dropLink(form, drops.closest('.sc-links__row'));
  else if (target.closest('[data-adds-link]')) {
    addLink(form).focus();
    followLinks(form);
  } else if (target.closest('[data-uploads]')) document.querySelector('#sc-evidence-upload input[type="file"]').click();

  // ── A transcript already kept: each opening starts again from the last ones ──
  else if (target.closest('[data-opens="sc-transcripts"]')) {
    const search = document.querySelector('#sc-transcripts input[name="q"]');
    search.value = '';
    window.htmx.trigger(search, 'kotbo:opens');
  }
  const attaches = target.closest('[data-attaches]');
  if (attaches) {
    addLinks(form, [attaches.dataset.attaches]);
    attaches.closest('dialog').close();
  }
});

// ── A file, sent as soon as it is picked ──
document.addEventListener('change', ({ target }) => {
  if (!target.matches('#sc-evidence-upload input[type="file"]')) return;
  const [file] = target.files;
  const { form } = target;
  if (!file) return;
  if (file.size > LARGEST_FILE) {
    target.value = '';
    notices.error(form.dataset.tooLarge);
    return;
  }
  form.elements.fileName.value = file.name;
  form.elements.mimeType.value = file.type;
  form.requestSubmit();
});
document.addEventListener('htmx:afterRequest', ({ target }) => {
  if (target.id === 'sc-evidence-upload') target.elements.data.value = '';
});
