// The card of an announcement as Discord will show it, drawn while it is written.
// A picture Discord won't load shows as lost, even when the browser could show it.
import { markdownOf } from 'kotbo/markdown';
import { onPage } from 'kotbo/page';

const USUAL_COLOUR = '#5865F2';
const UNKNOWN = '❓';
const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
onPage('#announcement', (form, signal) => {
  const fields = form.elements;
  const card = document.querySelector('[data-embed-preview]');
  const part = (name) => card.querySelector(`[data-part="${name}"]`);

  // ── The emojis, from their window ───────────────────────────────────────────
  let emojis;

  function byName() {
    if (emojis) return emojis;
    emojis = new Map();
    for (const { dataset } of document.querySelectorAll('#bc-emojis [data-emoji]')) {
      if (!dataset.name) continue;
      emojis.set(dataset.name, dataset);
      emojis.set(dataset.key, dataset);
    }
    return emojis;
  }

  /**
   * The names between colons, replaced as the bot will. The whole forms
   * `<:name:id>` are read first, so that no name is taken inside them.
   */
  function withEmojis(text, replacement, { inWhole }) {
    return text.replace(/<a?:(\w+):\d+>|:(\w+):/g, (written, whole, short) => {
      const emoji = byName().get(whole ?? short);
      return !emoji || (whole && !inWhole) ? written : replacement(emoji);
    });
  }

  const inMessage = (text) => withEmojis(text, ({ formatted }) => formatted, { inWhole: false });
  /** Discord shows no emoji of a server in a title or a footer. */
  const inPlain = (text) => withEmojis(text, ({ glyph }) => glyph || UNKNOWN, { inWhole: true });

  // ── The pictures ────────────────────────────────────────────────────────────
  /** A link of Discord's own that expires, a picture written in the link, or no link. */
  function isUnloadable(address) {
    if (address.startsWith('data:')) return true;
    try {
      const { hostname, searchParams } = new URL(address);
      return /(^|\.)(cdn\.discordapp\.com|media\.discordapp\.net)$/.test(hostname) && searchParams.has('ex') && searchParams.has('hm');
    } catch {
      return true;
    }
  }

  function drawPicture(name, address) {
    const frame = part(name);
    const [image, lost] = frame.children;
    const isLost = Boolean(address) && isUnloadable(address);
    frame.hidden = !address;
    // Not asked again at each letter written elsewhere.
    if (frame.dataset.shown === address) return;
    frame.dataset.shown = address;
    image.hidden = isLost;
    lost.hidden = !isLost;
    if (address && !isLost) image.src = address;
    else image.removeAttribute('src');
  }

  for (const name of ['thumbnail', 'image']) {
    const [image, lost] = part(name).children;
    image.addEventListener('error', () => {
      image.hidden = true;
      lost.hidden = false;
    });
  }

  // ── The card ────────────────────────────────────────────────────────────────
  const now = () => new Date().toLocaleString(LANGUAGE, { dateStyle: 'short', timeStyle: 'short' });

  function draw() {
    const colour = fields.color.value;
    card.querySelector('article').style.setProperty('--embed-color', CSS.supports('color', colour) ? colour : USUAL_COLOUR);
    const [title, message, footer] = [fields.title.value, fields.message.value, fields.footerText.value];
    part('title').hidden = !title;
    part('title').textContent = inPlain(title);
    part('body').hidden = !message;
    part('body').replaceChildren(markdownOf(inMessage(message)));
    part('empty').hidden = Boolean(message);
    // The date goes with the footer, as when it is sent.
    part('footer').hidden = !footer;
    part('footer').textContent = `${inPlain(footer)} • ${now()}`;
    drawPicture('thumbnail', fields.thumbnailUrl.value.trim());
    drawPicture('image', fields.imageUrl.value.trim());
  }

  form.addEventListener('input', draw);
  document.addEventListener('kotbo:replaced', ({ target }) => {
    if (target.id !== 'bc-emojis-list') return;
    emojis = undefined;
    draw();
  }, { signal });
  part('now').textContent = now();
  draw();
});
