// What the staff makes of a suggestion, the first time or again: one dialog,
// filled from the card it is opened from.
const dialog = document.getElementById('suggestion-decision');
const form = dialog.querySelector('form');
const part = (name) => dialog.querySelector(`[data-part="${name}"]`);
const title = document.getElementById('suggestion-decision-title');
const said = JSON.parse(dialog.dataset.said);
const needsComment = dialog.dataset.needsComment !== undefined;
const { longest } = part('count').dataset;
const { status, responseText: comment } = form.elements;
const submit = part('submit');
let opened;

function refusal(isReopening) {
  const written = comment.value.trim();
  if (needsComment && !isReopening && !written) return said.required;
  if (written.length > Number(longest)) return said.tooLong;
  return status.value === opened.status && written === (opened.response ?? '').trim() ? said.unchanged : '';
}

function check() {
  const isReopening = status.value === 'PENDING';
  const refused = refusal(isReopening);
  part('reopens').hidden = !isReopening;
  part('comment').hidden = isReopening;
  // Reopened, a suggestion has no answer any more.
  part('comment').disabled = isReopening;
  part('count').textContent = `${comment.value.trim().length} / ${longest}`;
  submit.disabled = Boolean(refused);
  submit.title = refused;
  submit.classList.toggle('btn-danger', status.value === 'REJECTED');
  submit.classList.toggle('btn-primary', status.value !== 'REJECTED');
  submit.querySelector('span').textContent = isReopening ? said.reopen : said.submit;
}

document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-decides]');
  if (!button) return;
  opened = JSON.parse(button.dataset.decides);
  const isPending = opened.status === 'PENDING';
  form.dataset.writes = `POST ${dialog.dataset.api}/${opened.id}/resolve`;
  title.textContent = isPending ? said.title : said.revise;
  part('about').textContent = opened.about;
  part('content').textContent = opened.content;
  form.querySelector('[name="status"][value="PENDING"]').closest('label').hidden = isPending;
  status.value = isPending ? 'APPROVED' : opened.status;
  comment.value = opened.response ?? '';
  check();
  dialog.showModal();
});
form.addEventListener('input', check);
