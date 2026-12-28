// The messages as Discord will show them.
import { markdownOf } from 'kotbo/markdown';
import { fieldOf, fill, form, kindRows, texts, value } from './shown.js';

export const isAddress = (text) => /^https?:\/\/\S+$/.test(text?.trim() ?? '');

export function drawPreview(embed, { title, body, color, footer = '', image = '', thumbnail = '', author = '', authorIcon = '' }) {
  const part = (name) => embed.querySelector(`[data-part="${name}"]`);
  embed.style.setProperty('--embed-color', color || '#5865F2');
  part('title').replaceChildren(markdownOf(title));
  part('title').hidden = !title;
  part('body').replaceChildren(markdownOf(body));
  part('footer').textContent = footer;
  part('footer').hidden = !footer;
  part('author-name').textContent = author;
  part('author').hidden = !author;
  for (const [name, address] of [['image', image], ['thumbnail', thumbnail], ['author-icon', authorIcon]]) {
    const picture = part(name);
    picture.hidden = !isAddress(address);
    if (picture.hidden) picture.removeAttribute('src');
    else if (picture.getAttribute('src') !== address.trim()) picture.src = address.trim();
  }
}

/** The welcome message as it will open, with examples in place of its variables. */
export function welcome(kind) {
  const own = (name) => (kind ? fieldOf(kind, name).value : '');
  const typeLabel = own('label') || (kindRows()[0] && fieldOf(kindRows()[0], 'label').value) || 'Ticket';
  const filled = (text) => text
    .replaceAll('\\n', '\n')
    .replaceAll('{user}', `@${texts.member}`)
    .replaceAll('{username}', texts.member)
    .replaceAll('{staff_mention}', '@Staff')
    .replaceAll('{type_label}', typeLabel)
    .replaceAll('{ticket_id}', 'a1b2c3')
    .replaceAll('{reason}', texts.reason)
    .replaceAll('{description}', texts.reason);
  return {
    title: filled(own('welcomeTitle') || value('ticketWelcomeTitle') || texts.welcomeTitle),
    body: filled(own('welcomeDesc') || value('ticketWelcomeDesc') || texts.welcomeDesc),
    color: own('embedColor') || value('ticketWelcomeColor') || '#5865F2',
    footer: filled(own('embedFooter') || value('ticketWelcomeFooter') || texts.welcomeFooter),
    image: own('embedImage') || value('ticketWelcomeImage'),
    thumbnail: own('embedThumbnail') || value('ticketWelcomeThumbnail'),
  };
}

/** The kind as the panel lists it. */
const kindLine = (row) => `${fieldOf(row, 'emoji').value || '📩'} **${fieldOf(row, 'label').value}** - ${fieldOf(row, 'description').value}`;

export function drawPreviews() {
  drawPreview(form.querySelector('[data-preview="panel"]'), {
    title: value('ticketEmbedTitle') || texts.embedTitle,
    body: (value('ticketEmbedDesc') || texts.embedDesc) + (value('ticketPanelShowTypes') ? `\n\n${kindRows().map(kindLine).join('\n')}` : ''),
    color: value('ticketEmbedColor'),
    footer: value('ticketEmbedFooter'),
    image: value('ticketEmbedImage'),
    thumbnail: value('ticketEmbedThumbnail'),
    author: value('ticketEmbedAuthorName'),
    authorIcon: value('ticketEmbedAuthorIcon'),
  });
  drawPreview(form.querySelector('[data-preview="welcome"]'), welcome(null));
  const seconds = Math.min(30, Math.max(5, Number(value('ticketRecordingNoticeSeconds')) || 10));
  drawPreview(form.querySelector('[data-preview="notice"]'), {
    title: `ℹ️ ${texts.noticeTitle}`,
    body: `${value('ticketRecordingNoticeText').trim() || texts.noticeText}\n\n⏳ ${fill(texts.noticeCountdown, { seconds })}`,
    color: '#5865f2',
  });
}
