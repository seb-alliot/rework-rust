// The lists of `pages/dashboard/security/nickname_moderation.html`.
//   <input data-not-among="…" data-already="…">  refuses a text one of these
//                                                elements already has
//   <button data-keeps-others="whitelist">       sends its list without its item
import { notices } from 'kotbo/notices';

const written = (element) => element.dataset.word ?? element.value;

document.addEventListener('input', ({ target }) => {
  const { notAmong, already } = target.dataset;
  if (!notAmong) return;
  const value = target.value.trim().toLowerCase();
  const isKnown = [...document.querySelectorAll(notAmong)].some((element) => written(element) === value);
  target.setCustomValidity(isKnown ? already : '');
});

// Read when the write goes out: the list may have changed while it could be undone.
// On the button itself, which may have left the page meanwhile.
document.addEventListener('click', ({ target }) => {
  const button = target.closest('[data-keeps-others]');
  if (!button) return;
  const name = button.dataset.keepsOthers;
  const removed = button.closest('li').querySelector('input').value;
  button.addEventListener('kotbo:write', ({ detail }) => {
    const kept = [...document.querySelectorAll(`[data-live-part] input[name="${name}"]`)].map(({ value }) => value);
    detail.bodies = [{ [name]: kept.filter((value) => value !== removed) }];
  }, { once: true });
}, { capture: true });

const search = document.querySelector('[data-member-search]');
const members = search.closest('form');

// A member is left alone as soon as they are picked.
search.addEventListener('change', ({ target }) => {
  if (target.type !== 'hidden' || !target.value) return;
  const isKnown = [...members.querySelectorAll('[data-live-part] input')].some(({ value }) => value === target.value);
  if (isKnown) notices.error(members.dataset.already);
  else members.requestSubmit();
  search.dispatchEvent(new Event('kotbo:clear'));
});

document.addEventListener('kotbo:written', ({ target }) => {
  const added = target.querySelector?.('#allowed-nickname');
  if (added) added.value = '';
});
