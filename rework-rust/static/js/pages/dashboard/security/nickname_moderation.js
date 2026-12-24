// The lists of `pages/dashboard/security/nickname_moderation.html`.
//   <input data-not-among="…" data-already="…">  refuses a text one of these
//                                                elements already has
import { notices } from 'kotbo/notices';

const written = (element) => element.dataset.word ?? element.value;

document.addEventListener('input', ({ target }) => {
  const { notAmong, already } = target.dataset;
  if (!notAmong) return;
  const value = target.value.trim().toLowerCase();
  const isKnown = [...document.querySelectorAll(notAmong)].some((element) => written(element) === value);
  target.setCustomValidity(isKnown ? already : '');
});

// A member is left alone as soon as they are picked.
document.addEventListener('change', ({ target }) => {
  const search = target.closest('#exempt-members [data-member-search]');
  if (!search || target.type !== 'hidden' || !target.value) return;
  const members = search.closest('form');
  const isKnown = [...members.querySelectorAll('li input')].some(({ value }) => value === target.value);
  if (isKnown) notices.error(members.dataset.already);
  else members.requestSubmit();
  search.dispatchEvent(new Event('kotbo:clear'));
});
