// The tutoring: what its forms can't say in HTML.

// The whole list: those going on or those ended, and the search.
const list = document.querySelector('[data-tutoring-list]');
if (list) {
  const section = list.closest('[data-tutorings]');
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

// No one tutors themself.
const apprentice = document.querySelector('[data-apprentice]');
apprentice?.addEventListener('change', () => {
  const mentor = apprentice.form.querySelector('[data-mentor]');
  for (const option of mentor.options) option.hidden = option.value !== '' && option.value === apprentice.value;
  if (mentor.selectedOptions[0]?.hidden) mentor.value = '';
});

// « Conclude », « Validate » and « Don't validate » open the same decision.
for (const button of document.querySelectorAll('[data-picks]')) {
  button.addEventListener('click', () => {
    const radio = document.querySelector(`[data-decision] input[name="status"][value="${button.dataset.picks}"]`);
    if (!radio) return;
    radio.checked = true;
    radio.dispatchEvent(new Event('change', { bubbles: true }));
  });
}

// An objective without a step goes in the usual one.
const item = document.querySelector('[data-tutoring-item]');
item?.addEventListener('kotbo:write', ({ detail }) => {
  for (const body of detail.bodies) body.category = String(body.category ?? '').trim() || item.dataset.stepDefault;
});
