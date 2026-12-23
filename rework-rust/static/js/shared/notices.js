// What a page says without holding the member, and what it asks before a write that
// can't be undone. Drawn by `components/feedback/notices.html`, which
// the dashboard's layout holds.
const MOST_SHOWN = 4;
const USUAL_TIME = 5000;
const KEPT_KEY = 'kotbo_notices';
// Those of a page left longer ago aren't shown any more.
const KEPT_FOR = 15_000;

const zone = document.querySelector('[data-notices-shown]');
const model = zone?.querySelector('template');
const asking = document.getElementById('confirmation');

/** What is shown, with what shows it again. */
const shown = new Map();

/** `link`: `{ href, textContent }`, where the notice leads. */
function say(tone, text, { time = USUAL_TIME, link } = {}) {
  // The same one starts over.
  for (const [notice, said] of shown) if (said.tone === tone && said.text === text) remove(notice);
  const notice = model.content.cloneNode(true).querySelector(`.notice--${tone}`);
  notice.querySelector('[data-said]').textContent = text;
  if (link) notice.querySelector('[data-said]').after(Object.assign(document.createElement('a'), { className: 'notice__link', ...link }));
  notice.querySelector('button').addEventListener('click', () => remove(notice));

  let timer;
  let left = time;
  let since;
  const run = () => {
    since = Date.now();
    clearTimeout(timer);
    timer = setTimeout(() => remove(notice), left);
  };
  const hold = () => {
    clearTimeout(timer);
    left -= Date.now() - since;
  };
  // Time enough to read it, or to follow its link.
  notice.addEventListener('mouseenter', hold);
  notice.addEventListener('mouseleave', run);

  // Outside an open window, nothing can be read nor clicked.
  ([...document.querySelectorAll('dialog[open]')].at(-1) ?? document.body).append(zone);
  zone.append(notice);
  shown.set(notice, { tone, text, link, timeLeft: () => Math.max(left - (Date.now() - since), 1000) });
  for (const older of [...shown.keys()].slice(0, -MOST_SHOWN)) remove(older);
  run();
}

function remove(notice) {
  shown.delete(notice);
  notice.remove();
}

if (zone) {
  // It outlives the window it was shown in, closed or drawn again. `close` doesn't
  // bubble.
  document.addEventListener('close', () => document.body.append(zone), { capture: true });
  document.addEventListener('kotbo:replaced', () => { if (!zone.isConnected) document.body.append(zone); });

  // What was said stays when the page reloads, or when another one opens.
  addEventListener('pagehide', () => {
    const said = [...shown].map(([, { tone, text, link, timeLeft }]) => ({ tone, text, link, time: timeLeft() }));
    if (said.length) sessionStorage.setItem(KEPT_KEY, JSON.stringify({ at: Date.now(), said }));
    for (const notice of [...shown.keys()]) remove(notice);
  });
  const { at = 0, said = [] } = JSON.parse(sessionStorage.getItem(KEPT_KEY) ?? '{}');
  sessionStorage.removeItem(KEPT_KEY);
  if (Date.now() - at < KEPT_FOR) for (const { tone, text, ...options } of said) say(tone, text, options);
}

export const notices = {
  success: (text, options) => say('success', text, options),
  error: (text, options) => say('error', text, options),
  warning: (text, options) => say('warning', text, options),
  info: (text, options) => say('info', text, options),
};

const CONFIRMS = { danger: 'btn-danger', warning: 'btn-primary', usual: 'btn-primary' };
let answers;

/**
 * Whether the member confirms. `impacts`: what it leads to, a line each. `tone`:
 * `warning` or `danger`. `word`: to be written first.
 */
export function confirms({ title, description = '', impacts = [], confirmLabel, tone = 'usual', word }) {
  // One question at a time: the one before is left.
  answers?.(false);
  const heading = asking.querySelector('.modal__title');
  heading.textContent = title || heading.dataset.usual;
  asking.dataset.tone = tone;
  const about = document.getElementById('confirmation-about');
  about.textContent = description;
  about.hidden = !description;

  const led = asking.querySelector('[data-impacts]');
  led.hidden = !impacts.length;
  led.querySelector('ul').replaceChildren(...impacts.map((impact) => {
    const line = led.querySelector('template').content.cloneNode(true);
    line.querySelector('span').textContent = impact;
    return line;
  }));

  const yes = asking.querySelector('[data-confirms-it]');
  yes.textContent = confirmLabel || (tone === 'danger' ? yes.dataset.deletes : yes.dataset.usual);
  yes.className = `btn ${CONFIRMS[tone]}`;
  yes.disabled = Boolean(word);
  const written = asking.querySelector('[data-word]');
  const field = written.querySelector('input');
  written.hidden = !word;
  written.querySelector('b').textContent = word ?? '';
  field.value = '';
  field.placeholder = word ?? '';
  field.oninput = () => { yes.disabled = field.value !== word; };

  asking.returnValue = '';
  if (!asking.open) asking.showModal();
  (word ? field : tone === 'danger' ? asking.querySelector('[data-closes]') : yes).focus();
  return new Promise((resolve) => { answers = resolve; });
}

/**
 * The same for a question written as one text: its title, then what it means, and
 * its impacts on lines starting with `• `.
 */
export function asks(question, { confirmLabel, tone, word } = {}) {
  const [title, ...lines] = question.split('\n').map((line) => line.trim()).filter(Boolean);
  const isImpact = (line) => line.startsWith('• ');
  return confirms({
    title,
    description: lines.filter((line) => !isImpact(line)).join('\n'),
    impacts: lines.filter(isImpact).map((line) => line.slice(2)),
    confirmLabel,
    tone,
    word,
  });
}

asking?.addEventListener('close', () => {
  answers?.(asking.returnValue === 'yes');
  answers = null;
});

const offering = document.getElementById('offered');
offering?.querySelector('[data-copies-it]').addEventListener('click', async ({ currentTarget: { dataset } }) => {
  const field = offering.querySelector('input');
  field.select();
  // Refused, the text is there, picked, to be copied by hand.
  await navigator.clipboard.writeText(field.value).then(() => notices.success(dataset.copied)).catch(() => null);
});

/** A window with a text to copy, such as a link just made: `title`, then `value`.
 * Done once it is closed. */
export function offer(title, value) {
  offering.querySelector('.modal__title').textContent = title;
  const field = offering.querySelector('input');
  field.value = value;
  offering.showModal();
  field.select();
  return new Promise((resolve) => { offering.addEventListener('close', () => resolve(), { once: true }); });
}
