// The tutoring: what its forms can't say in HTML. Those the server draws again are
// arranged as they come.

// The whole list: those going on or those ended, and the search.
function followList(section) {
  const list = section.querySelector('[data-tutoring-list]');
  if (!list) return;
  const search = section.querySelector('[data-tutoring-search]');
  const none = section.querySelector('[data-tutoring-none]');
  const show = () => {
    const shown = section.querySelector('input[name="shown"]:checked')?.value ?? 'ongoing';
    const query = search.value.trim().toLowerCase();
    let count = 0;
    for (const card of list.children) {
      card.hidden = card.dataset.ongoing !== shown || (query !== '' && !card.dataset.words.includes(query));
      if (!card.hidden) count += 1;
    }
    list.hidden = count === 0;
    none.hidden = count !== 0;
  };
  section.addEventListener('change', show);
  search.addEventListener('input', show);
  show();
}

const arrange = (part) => part.querySelectorAll('[data-tutorings]').forEach(followList);
arrange(document);
document.addEventListener('kotbo:added', ({ target }) => arrange(target));

// No one tutors themself.
document.addEventListener('change', ({ target }) => {
  if (!target.matches('[data-apprentice]')) return;
  const mentor = target.form.querySelector('[data-mentor]');
  for (const option of mentor.options) option.hidden = option.value !== '' && option.value === target.value;
  if (mentor.selectedOptions[0]?.hidden) mentor.value = '';
});

// « Conclude », « Validate » and « Don't validate » open the same decision.
document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-picks]');
  const radio = button && document.querySelector(`[data-decision] input[name="status"][value="${button.dataset.picks}"]`);
  if (!radio) return;
  radio.checked = true;
  radio.dispatchEvent(new Event('change', { bubbles: true }));
});
