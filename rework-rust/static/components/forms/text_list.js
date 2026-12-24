// The lists of `text_list.html`: what is written, or picked among the emojis, is
// added to them. The same text isn't kept twice, whatever its case; an emoji of
// the server is kept as its id, which a new name doesn't change.
const CUSTOM = /^<?a?:[^:\s]+:(\d{15,25})>?$/;
const ID = /^\d{15,25}$/;

function imageOf(id) {
  return Object.assign(new Image(), { crossOrigin: 'anonymous', alt: id, src: `https://cdn.discordapp.com/emojis/${id}.webp?size=32&quality=lossless` });
}

function start(box) {
  const items = box.querySelector('ul');
  const draft = box.querySelector('[data-draft]');
  const adds = box.querySelector('[data-adds-text]');
  const template = box.querySelector('template');
  const holdsEmojis = box.dataset.textList === 'emojis';
  const most = Number(box.dataset.most) || Infinity;

  const fields = () => [...items.querySelectorAll('input')];
  const keyOf = (value) => (holdsEmojis ? value : value.toLowerCase());
  const show = (row) => {
    const { value } = row.querySelector('input');
    if (holdsEmojis && ID.test(value)) row.querySelector('span').replaceChildren(imageOf(value));
  };
  items.querySelectorAll('li:has(input)').forEach(show);
  if (!draft) return;

  const onlyWhen = box.dataset.requiredWhen && draft.form.elements[box.dataset.requiredWhen];
  onlyWhen?.addEventListener('change', check);

  function check() {
    const count = fields().length;
    adds.disabled = !draft.value.trim() || count >= most;
    const isNeeded = !count && (!onlyWhen || onlyWhen.checked);
    draft.setCustomValidity(isNeeded ? box.dataset.required ?? '' : '');
  }

  function changed() {
    check();
    box.dispatchEvent(new Event('input', { bubbles: true }));
  }

  function add(written) {
    const text = written.trim();
    const value = (holdsEmojis && text.match(CUSTOM)?.[1]) || text;
    if (!value || fields().length >= most || fields().some((field) => keyOf(field.value) === keyOf(value))) return;
    const row = template.content.cloneNode(true).firstElementChild;
    row.querySelector('input').value = value;
    row.querySelector('span').textContent = value;
    row.querySelector('button').setAttribute('aria-label', box.dataset.removes.replace(/\{\w+\}/, () => value));
    show(row);
    const none = items.querySelector('.text-list__none');
    if (none) none.before(row);
    else items.append(row);
    changed();
  }

  function commit() {
    add(draft.value);
    draft.value = '';
    check();
  }

  draft.addEventListener('input', check);
  draft.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' || event.isComposing) return;
    event.preventDefault();
    commit();
  });
  adds.addEventListener('click', () => {
    commit();
    draft.focus();
  });
  box.querySelector('[data-emoji-field]')?.addEventListener('change', ({ currentTarget: holder, target }) => {
    add(target.value);
    target.value = '';
    holder.dispatchEvent(new Event('kotbo:filled', { bubbles: true }));
  });
  items.addEventListener('click', ({ target }) => {
    const drops = target.closest('[data-drops]');
    if (!drops) return;
    drops.closest('li').remove();
    draft.focus();
    changed();
  });
  check();
}

const startAll = (within) => within.querySelectorAll('[data-text-list]').forEach(start);
startAll(document);
// A part of the page drawn again.
document.addEventListener('kotbo:replaced', ({ target }) => startAll(target));
