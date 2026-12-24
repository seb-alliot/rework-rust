// The rank card: the choices stay here until they are saved. The bot draws the
// preview with the code of `/rank`, asked once the clicks pause; it comes as an
// image, painted on the canvas. Once saved, the card is drawn again, with what the
// bot kept.
import { notices } from 'kotbo/notices';

const PREVIEW_WAIT = 250;
const LIST_FIELDS = ['emojis', 'badges'];

/** The same for two cards holding the same choices, whatever the order of their keys. */
const signature = (choices) => JSON.stringify([
  choices.backgroundId, choices.fontId, choices.emojis, choices.frameId,
  choices.patternId, choices.barStyleId, choices.titleId, choices.badges,
]);

function dress(card) {
  const saved = JSON.parse(card.dataset.saved);
  const usual = JSON.parse(card.dataset.usual);
  const draft = structuredClone(saved);

  const form = document.getElementById('pf-card-form');
  const save = document.getElementById('pf-card-save');
  const reset = document.getElementById('pf-card-reset');
  const unsaved = document.getElementById('pf-card-unsaved');
  const canvas = document.getElementById('pf-card-canvas');
  const failed = document.getElementById('pf-card-failed');
  const loading = document.getElementById('pf-card-loading');
  const note = document.getElementById('pf-card-note');

  function show() {
    for (const button of card.querySelectorAll('[data-field]')) {
      button.setAttribute('aria-pressed', String((draft[button.dataset.field] ?? '') === button.dataset.value));
    }
    for (const button of card.querySelectorAll('[data-badge]')) {
      button.setAttribute('aria-pressed', String(draft.badges.includes(button.dataset.badge)));
    }
    for (const button of card.querySelectorAll('[data-emoji]')) {
      button.setAttribute('aria-pressed', String(draft.emojis.includes(button.dataset.emoji)));
    }
    document.getElementById('pf-card-badges').textContent = draft.badges.length;
    document.getElementById('pf-card-emojis').textContent = draft.emojis.length;
    const isEdited = signature(draft) !== signature(saved);
    save.disabled = !isEdited;
    save.title = isEdited ? '' : save.dataset.unchanged;
    unsaved.hidden = !isEdited;
    reset.disabled = signature(draft) === signature(usual);
    // What the form sends; without one, `kotbo:write` below.
    if (form) for (const [name, value] of Object.entries(draft)) form.elements[name].value = Array.isArray(value) ? JSON.stringify(value) : value ?? '';
  }

  /** Adds `value` to the list `field`, or takes it out; says so when it is full. */
  function toggle(field, value, most, limit) {
    const list = draft[field];
    if (list.includes(value)) {
      draft[field] = list.filter((entry) => entry !== value);
    } else if (list.length >= most) {
      notices.warning(limit);
      return;
    } else {
      draft[field] = [...list, value];
    }
  }

  // The preview.
  let turn = 0;
  let waiting;

  async function preview() {
    const mine = ++turn;
    loading.hidden = false;
    try {
      const token = document.querySelector('input[name="csrf_token"]')?.value ?? '';
      const response = await fetch(card.dataset.preview, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': token },
        body: JSON.stringify({
          ...draft,
          locale: document.documentElement.lang === 'en' ? 'en' : 'fr',
          guildId: document.body.dataset.guild,
        }),
      });
      if (!response.ok) throw new Error(`preview: ${response.status}`);
      const image = await createImageBitmap(await response.blob());
      if (mine !== turn) return;
      canvas.getContext('2d').drawImage(image, 0, 0, canvas.width, canvas.height);
      image.close();
      const isReal = response.headers.get('X-Rank-Card-Preview') === 'real';
      note.textContent = isReal ? note.dataset.real : note.dataset.sample;
      setFailed(false);
    } catch {
      if (mine === turn) setFailed(true);
    } finally {
      if (mine === turn) loading.hidden = true;
    }
  }

  function setFailed(hasFailed) {
    failed.hidden = !hasFailed;
    canvas.parentElement.classList.toggle('pf-card__preview--failed', hasFailed);
  }

  function changed() {
    show();
    clearTimeout(waiting);
    waiting = setTimeout(preview, PREVIEW_WAIT);
  }

  card.addEventListener('click', ({ target }) => {
    const button = target.closest('button');
    if (!button || button.disabled) return;
    const { field, value, badge, emoji } = button.dataset;
    if (field) draft[field] = field === 'titleId' && !value ? null : value;
    else if (badge) toggle('badges', badge, Number(card.dataset.mostBadges), card.dataset.badgeLimit);
    else if (emoji) toggle('emojis', emoji, Number(card.dataset.mostEmojis), card.dataset.emojiLimit);
    else return;
    changed();
  });

  reset.addEventListener('click', () => {
    Object.assign(draft, structuredClone(usual));
    changed();
  });

  // `declared_actions.js` sends what the button declares: the card goes with it.
  save.addEventListener('kotbo:write', ({ detail }) => {
    detail.bodies[0] = Object.fromEntries(Object.entries(draft).map(
      ([name, value]) => [name, LIST_FIELDS.includes(name) ? [...value] : value],
    ));
  });

  changed();
}

const dressed = new WeakSet();
function dressIn(root) {
  const card = root.querySelector('#pf-card');
  if (!card || dressed.has(card)) return;
  dressed.add(card);
  dress(card);
}
dressIn(document);
document.addEventListener('kotbo:added', ({ target }) => dressIn(target));
