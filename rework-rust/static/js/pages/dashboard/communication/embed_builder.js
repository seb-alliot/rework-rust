// The message being written: its fields, what Discord will show of it, the
// models kept in this browser, and what is sent to the bot.
import { markdownOf } from 'kotbo/markdown';
import { notices } from 'kotbo/notices';

const page = document.querySelector('[data-embed-builder]');
const form = page.querySelector('[data-embed-form]');
const texts = page.dataset;
const mentioned = JSON.parse(texts.mentioned);
const { channelId, messageId, content } = form.elements;
const sends = form.querySelector('[data-sends]');
const fieldRows = form.querySelector('[data-fields]');
const picker = form.querySelector('[data-color-picker]');

const USUAL_COLOR = '#5865F2';
const TEXTS = ['title', 'description', 'color', 'thumbnailUrl', 'imageUrl', 'url', 'authorName', 'authorIconUrl', 'authorUrl', 'footerText', 'footerIconUrl'];

// ── The embed, as the fields hold it ────────────────────────────────────────
const fieldOf = (row) => ({
  name: row.querySelector('[data-field-name]').value,
  value: row.querySelector('[data-field-value]').value,
  inline: row.querySelector('[data-field-inline]').checked,
});

function written() {
  const embed = Object.fromEntries(TEXTS.map((name) => [name, form.elements[name].value]));
  return { ...embed, timestamp: form.elements.timestamp.checked, fields: [...fieldRows.children].map(fieldOf) };
}

const hasEmbed = ({ title, description, authorName, footerText, fields, imageUrl, thumbnailUrl }) =>
  Boolean(title || description || authorName || footerText || fields.length > 0 || imageUrl || thumbnailUrl);

function addField(field = { name: '', value: '', inline: false }) {
  if (fieldRows.children.length >= Number(texts.mostFields)) return;
  const row = form.querySelector('[data-field-blank]').content.firstElementChild.cloneNode(true);
  const at = crypto.randomUUID();
  row.querySelector('[data-field-name]').value = field.name ?? '';
  row.querySelector('[data-field-value]').value = field.value ?? '';
  row.querySelector('[data-field-inline]').checked = Boolean(field.inline);
  row.querySelectorAll('.field').forEach((part, index) => {
    part.querySelector('.input').id = `eb-field-${at}-${index}`;
    part.querySelector('label').htmlFor = `eb-field-${at}-${index}`;
  });
  fieldRows.append(row);
}

/** Puts `embed`, of a model, in the fields. */
function fill(embed) {
  for (const name of TEXTS) form.elements[name].value = embed[name] ?? (name === 'color' ? USUAL_COLOR : '');
  form.elements.timestamp.checked = Boolean(embed.timestamp);
  fieldRows.replaceChildren();
  for (const field of Array.isArray(embed.fields) ? embed.fields : []) addField(field);
}

// ── What Discord will show ──────────────────────────────────────────────────
const made = (name, className, ...children) => {
  const element = document.createElement(name);
  if (className) element.className = className;
  element.append(...children);
  return element;
};
const image = (address, className) => Object.assign(made('img', className), { src: address, alt: '', crossOrigin: 'anonymous' });
const linked = (address, shown) => (address ? Object.assign(made('a', '', shown), { href: address, target: '_blank', rel: 'noopener noreferrer' }) : shown);

// Stands for a mention in the text, while its marks are read.
const HOLDER = /([\uE000-\uF8FF])/;

function mention(kind, id) {
  const known = kind === '#' ? mentioned.channels[id] : mentioned.roles[id];
  if (!known) return null;
  const shown = made('b', 'eb__mention', kind === '#' ? `#${known}` : `@${known.name}`);
  if (known.color) shown.style.color = known.color;
  return shown;
}

/** `text` as Discord shows it, the roles and channels it mentions by name. */
function drawn(text) {
  const kept = [];
  const held = text.replace(/[\uE000-\uF8FF]/g, '').replace(/<(@&|#)(\d+)>/g, (tag, kind, id) => {
    const shown = mention(kind, id);
    return shown ? String.fromCharCode(0xE000 + kept.push(shown) - 1) : tag;
  });
  const shown = markdownOf(held);
  const walker = document.createTreeWalker(shown, NodeFilter.SHOW_TEXT);
  const nodes = [];
  while (walker.nextNode()) nodes.push(walker.currentNode);
  for (const node of nodes) {
    const parts = node.data.split(HOLDER);
    if (parts.length > 1) node.replaceWith(...parts.map((part) => kept[part.charCodeAt(0) - 0xE000] ?? part));
  }
  return shown;
}

function embedShown(embed) {
  const shown = made('article', 'discord-embed-preview eb__embed');
  shown.style.setProperty('--embed-color', CSS.supports('color', embed.color) ? embed.color : USUAL_COLOR);
  if (embed.authorName) {
    const author = made('div', 'discord-embed-preview__author');
    if (embed.authorIconUrl) author.append(image(embed.authorIconUrl));
    author.append(linked(embed.authorUrl, made('span', '', drawn(embed.authorName))));
    shown.append(author);
  }
  if (embed.thumbnailUrl) shown.append(image(embed.thumbnailUrl, 'discord-embed-preview__thumbnail'));
  if (embed.title) shown.append(made('h3', 'discord-embed-preview__title', linked(embed.url, made('span', '', drawn(embed.title)))));
  if (embed.description) shown.append(made('div', 'discord-embed-preview__body', drawn(embed.description)));
  // A field shows only when whole: Discord would refuse it otherwise.
  const fields = embed.fields.filter(({ name, value }) => name && value);
  if (fields.length) {
    shown.append(made('dl', 'discord-embed-preview__fields', ...fields.map(({ name, value, inline }) =>
      made('div', inline ? 'discord-embed-preview__field--inline' : 'eb__field-whole', made('dt', '', drawn(name)), made('dd', '', drawn(value))))));
  }
  if (embed.imageUrl) shown.append(image(embed.imageUrl, 'discord-embed-preview__image'));
  if (embed.footerText || embed.timestamp) {
    const footer = made('p', 'discord-embed-preview__footer eb__footer');
    if (embed.footerText && embed.footerIconUrl) footer.append(image(embed.footerIconUrl));
    const now = new Date().toLocaleString(document.documentElement.lang, { dateStyle: 'short', timeStyle: 'short' });
    footer.append([embed.footerText, embed.timestamp && now].filter(Boolean).join(' • '));
    shown.append(footer);
  }
  return shown;
}

function draw() {
  const embed = written();
  const text = content.value.trim() ? content.value : '';
  const shownContent = page.querySelector('[data-shown-content]');
  shownContent.hidden = !text;
  shownContent.replaceChildren(drawn(text));
  page.querySelector('[data-shown-embed]').replaceChildren(...(hasEmbed(embed) ? [embedShown(embed)] : []));
  page.querySelector('[data-shown-nothing]').hidden = Boolean(text) || hasEmbed(embed);
  page.querySelector('[data-shown-channel]').textContent = `# ${mentioned.channels[channelId.value] ?? 'general'}`;
  form.querySelector('[data-fields-heading]').textContent = texts.fieldsCount.replace('{n}', embed.fields.length);
  const adds = form.querySelector('[data-adds-field]');
  if (!adds.title) adds.disabled = embed.fields.length >= Number(texts.mostFields);
  if (/^#[0-9a-f]{6}$/i.test(embed.color)) picker.value = embed.color.toLowerCase();
  if (!sends) return;
  sends.textContent = messageId.value.trim() ? texts.edit : texts.publish;
  sends.disabled = !channelId.value;
  sends.title = channelId.value ? '' : texts.pickChannel;
}

form.addEventListener('input', draw);
form.addEventListener('change', draw);
picker.addEventListener('input', () => {
  form.elements.color.value = picker.value;
});
form.querySelector('[data-adds-field]').addEventListener('click', () => {
  addField();
  draw();
});
fieldRows.addEventListener('click', ({ target }) => {
  if (!target.closest('[data-removes-field]')) return;
  target.closest('[data-field]').remove();
  draw();
});

// ── Sending ─────────────────────────────────────────────────────────────────
/** `value`, or nothing for the bot when it is empty. */
const orNone = (value) => value || undefined;

// Heard before the declared actions, which send the form.
form.addEventListener('submit', (event) => {
  const embed = written();
  const refusal = embed.fields.some(({ name, value }) => !name.trim() || !value.trim()) ? texts.emptyField
    : !content.value.trim() && !hasEmbed(embed) ? texts.noContent : '';
  if (!refusal && channelId.value) {
    form.dataset.says = messageId.value.trim() ? texts.edited : texts.sent;
    return;
  }
  event.preventDefault();
  event.stopPropagation();
  if (refusal && channelId.value) notices.error(refusal);
});
form.addEventListener('kotbo:write', ({ detail }) => {
  const embed = written();
  detail.bodies.splice(0, detail.bodies.length, {
    channelId: channelId.value,
    messageId: messageId.value.trim() || null,
    content: orNone(content.value.trim()),
    embed: hasEmbed(embed) ? {
      ...Object.fromEntries(TEXTS.map((name) => [name, orNone(embed[name])])),
      timestamp: orNone(embed.timestamp),
      fields: embed.fields.length > 0 ? embed.fields : undefined,
    } : undefined,
  });
});
// The message just sent is the one a second send changes.
form.addEventListener('kotbo:written', ({ detail }) => {
  if (detail.answer?.messageId) messageId.value = detail.answer.messageId;
  // The buttons are turned back on after this.
  setTimeout(draw);
});

// ── Models, kept in this browser ────────────────────────────────────────────
const KEPT_AT = `kotbo-embed-templates:${texts.guild || 'global'}`;
const modelRows = page.querySelector('[data-models]');
const modelSaid = page.querySelector('[data-model-said]');
const lang = document.documentElement.lang;

function models() {
  try {
    const kept = JSON.parse(localStorage.getItem(KEPT_AT) ?? '[]');
    return Array.isArray(kept) ? kept : [];
  } catch {
    return [];
  }
}

function listModels() {
  const kept = models();
  page.querySelector('[data-no-model]').hidden = kept.length > 0;
  modelRows.hidden = kept.length === 0;
  modelRows.replaceChildren(...kept.map((model) => {
    const loads = Object.assign(made('button', 'eb__model-name', model.name), { type: 'button', title: model.name });
    loads.dataset.loadsModel = model.id;
    const row = made('li', '', loads, made('span', 'eb__model-day', new Date(model.createdAt).toLocaleDateString(lang)));
    if ('mayDelete' in modelRows.dataset) {
      const deletes = Object.assign(made('button', 'btn btn-ghost btn-sm btn-icon eb__remove', '×'), { type: 'button', title: texts.modelDelete });
      deletes.setAttribute('aria-label', texts.modelDelete);
      deletes.dataset.deletesModel = model.id;
      row.append(deletes);
    }
    return row;
  }));
}

function keep(kept, said) {
  localStorage.setItem(KEPT_AT, JSON.stringify(kept));
  modelSaid.textContent = said;
  listModels();
}

page.querySelector('[data-saves-model]')?.addEventListener('click', () => {
  const named = page.querySelector('[data-model-new]');
  const name = named.value.trim() || texts.modelName.replace('{date}', new Date().toLocaleDateString(lang));
  const model = {
    id: crypto.randomUUID(),
    name,
    createdAt: new Date().toISOString(),
    embed: written(),
    content: orNone(content.value),
    targetChannelId: orNone(channelId.value),
    targetMessageId: orNone(messageId.value.trim()),
  };
  named.value = '';
  keep([model, ...models()].slice(0, Number(texts.mostModels)), texts.modelSaved.replace('{name}', name));
});

modelRows.addEventListener('click', ({ target }) => {
  const deletes = target.closest('[data-deletes-model]');
  if (deletes) return keep(models().filter(({ id }) => id !== deletes.dataset.deletesModel), texts.modelDeleted);
  const model = models().find(({ id }) => id === target.closest('[data-loads-model]')?.dataset.loadsModel);
  if (!model) return;
  fill(model.embed ?? {});
  content.value = model.content || '';
  messageId.value = model.targetMessageId || '';
  channelId.value = model.targetChannelId || '';
  // The searchable list shows what its select holds.
  channelId.dispatchEvent(new Event('change', { bubbles: true }));
  modelSaid.textContent = texts.modelLoaded.replace('{name}', model.name);
  draw();
});

listModels();
draw();
