// What the staff makes of a suggestion, the first time or again: one dialog,
// filled from the card it is opened from.
let dialog;
let form;
let said;
let opened;

const part = (name) => dialog.querySelector(`[data-part="${name}"]`);

function refusal(isReopening) {
  const { status, responseText: comment } = form.elements;
  const written = comment.value.trim();
  if (dialog.dataset.needsComment !== undefined && !isReopening && !written) return said.required;
  if (written.length > Number(part('count').dataset.longest)) return said.tooLong;
  return status.value === opened.status && written === (opened.response ?? '').trim() ? said.unchanged : '';
}

function check() {
  const { status, responseText: comment } = form.elements;
  const submit = part('submit');
  const isReopening = status.value === 'PENDING';
  const refused = refusal(isReopening);
  part('reopens').hidden = !isReopening;
  part('comment').hidden = isReopening;
  // Reopened, a suggestion has no answer any more.
  part('comment').disabled = isReopening;
  part('count').textContent = `${comment.value.trim().length} / ${part('count').dataset.longest}`;
  submit.disabled = Boolean(refused);
  submit.title = refused;
  submit.classList.toggle('btn-danger', status.value === 'REJECTED');
  submit.classList.toggle('btn-primary', status.value !== 'REJECTED');
  submit.querySelector('span').textContent = isReopening ? said.reopen : said.submit;
}

function open(suggestion) {
  opened = suggestion;
  const { status, responseText: comment } = form.elements;
  const isPending = opened.status === 'PENDING';
  part('submit').setAttribute('formaction', `${dialog.dataset.items}/${opened.id}/decide`);
  document.getElementById('suggestion-decision-title').textContent = isPending ? said.title : said.revise;
  part('about').textContent = opened.about;
  part('content').textContent = opened.content;
  dialog.querySelector('[data-ai-help]').dataset.names = JSON.stringify([opened.author]);
  form.querySelector('[name="status"][value="PENDING"]').closest('label').hidden = isPending;
  status.value = isPending ? 'APPROVED' : opened.status;
  comment.value = opened.response ?? '';
  check();
  dialog.showModal();
}

/** The page is drawn again after each decision, its dialog too. */
function connect() {
  const found = document.getElementById('suggestion-decision');
  if (found === dialog) return;
  dialog = found;
  if (!dialog) return;
  form = dialog.querySelector('form');
  said = JSON.parse(dialog.dataset.said);
  form.addEventListener('input', check);
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-decides]');
  if (button) open(JSON.parse(button.dataset.decides));
});
document.addEventListener('kotbo:replaced', connect);
connect();
