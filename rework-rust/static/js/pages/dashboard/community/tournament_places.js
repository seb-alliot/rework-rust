// The places of a lobby: each is given once.
const form = document.getElementById('lobby-places');

form?.addEventListener('change', () => {
  const fields = [...form.querySelectorAll('select')];
  const isWrong = new Set(fields.map((field) => field.value)).size < fields.length;
  const note = form.querySelector('[role="alert"]');
  note.hidden = !isWrong;
  note.textContent = isWrong ? form.dataset.refuses : '';
  fields[0].setCustomValidity(isWrong ? form.dataset.refuses : '');
});
