// `components/giveaways/announcement.html`: the announcement of a contest as
// Discord will show it, its words replaced and its marks read. It doubles what
// the bot does (`giveawayAppearance.ts`), which alone decides when it sends.
import { markdownOf } from 'kotbo/markdown';
import { known } from './known.js';

const LANGUAGE = document.documentElement.lang === 'fr' ? 'fr-FR' : 'en-GB';
const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;
// Around a mention while the words are replaced: absent from any name or text.
const OPENS = '\uE000';
const CLOSES = '\uE001';
const MENTION = new RegExp(`${OPENS}([^${CLOSES}]*)${CLOSES}`);
const mention = (name) => `${OPENS}@${name}${CLOSES}`;
// Set once: worked out at each drawing, the date would flicker at each key.
const sampleEnd = new Date(Date.now() + 2 * DAY);

/** How long until the end, in place of a Discord timestamp. */
function timeLeft(endsAt, { endsIn, days }) {
  const minutes = Math.max(1, Math.round((endsAt.getTime() - Date.now()) / MINUTE));
  if (minutes < 60) return `${endsIn} ${minutes} min`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${endsIn} ${hours} h`;
  return `${endsIn} ${days.replace('{n}', Math.round(hours / 24))}`;
}

function rewards(sample, labels) {
  let lines = '';
  if (sample.coins > 0) lines += `\n**${labels.coins}** +${sample.coins}`;
  if (sample.xp > 0) lines += `\n**${labels.xp}** +${sample.xp}`;
  if (sample.item) lines += `\n**${labels.item}** ${sample.item}`;
  if (sample.needValidation) lines += `\n*${labels.validation}*`;
  return lines ? `\n**${labels.rewardsTitle}**${lines}\n` : '';
}

function bonusRolesBlock(sample, labels) {
  if (sample.bonusRoles.length === 0) return '';
  const lines = [...sample.bonusRoles].sort((one, other) => other.weight - one.weight).map((role) => `${mention(role.name)} ×${role.weight}`);
  return `\n**${labels.bonusRolesTitle}**\n${lines.join('\n')}\n`;
}

/** `template`, its words replaced by those of `sample`. */
function filled(template, sample) {
  const { labels } = known;
  const words = {
    '{id}': labels.sampleId,
    '{prize}': sample.prize,
    '{lot}': sample.prize,
    '{winnerCount}': String(sample.winnerCount),
    '{gagnants}': String(sample.winnerCount),
    '{participants}': String(sample.participants),
    '{winners}': sample.winners.map(mention).join(', '),
    '{host}': mention(sample.host),
    '{organisateur}': mention(sample.host),
    '{server}': sample.server,
    '{serveur}': sample.server,
    '{endsAt}': sample.endsAt.toLocaleString(LANGUAGE, { timeZone: known.zone }),
    '{endsRelative}': timeLeft(sample.endsAt, labels),
    '{description}': sample.description ? `${sample.description}\n\n` : '',
    '{bonus}': rewards(sample, labels),
    '{bonusRoles}': bonusRolesBlock(sample, labels),
    '{minAccountAgeDays}': '7',
    '{minMemberAgeDays}': '3',
    '{minLevel}': '5',
  };
  // The marks of a mention are ours: a text holding some would draw its own.
  let text = (template ?? '').replaceAll(OPENS, '').replaceAll(CLOSES, '');
  for (const [word, value] of Object.entries(words)) text = text.replaceAll(word, value);
  return text;
}

/** `template` as Discord shows it, its mentions drawn. */
function shown(template, sample) {
  const content = markdownOf(filled(template, sample));
  const walker = document.createTreeWalker(content, NodeFilter.SHOW_TEXT);
  const texts = [];
  while (walker.nextNode()) texts.push(walker.currentNode);
  for (const node of texts) {
    const parts = node.data.split(MENTION);
    if (parts.length === 1) continue;
    node.replaceWith(...parts.map((part, index) => {
      if (index % 2 === 0) return part;
      const drawn = document.createElement('b');
      drawn.textContent = part;
      return drawn;
    }));
  }
  return content;
}

function picture(image, address) {
  const isShown = /^https:\/\//.test(address ?? '');
  if (isShown && image.getAttribute('src') !== address) image.src = address;
  image.hidden = !isShown;
  return isShown;
}

/** The emoji of the button: a text, or the picture of one of a server. */
function emoji(written) {
  const raw = (written ?? '').trim();
  if (!raw) return [];
  const own = raw.match(/^<(a?):(\w+):(\d+)>$/);
  if (!own) return [Object.assign(document.createElement('span'), { textContent: raw })];
  return [Object.assign(new Image(), { crossOrigin: 'anonymous', src: `https://cdn.discordapp.com/emojis/${own[3]}.${own[1] ? 'gif' : 'webp'}?size=48`, alt: `:${own[2]}:`, className: 'discord-markdown__emoji' })];
}

/**
 * Draws in `holder` what `look` would publish. `contest`: what is known of the
 * real one, in place of the example. `roles`: those with more chances, listed
 * when `showsRoles`.
 */
export function draw(holder, look, { contest = {}, roles = [], showsRoles = true } = {}) {
  const part = (name) => holder.querySelector(`[data-part="${name}"]`);
  const withRewards = holder.querySelector('[data-with-rewards]')?.checked ?? false;
  const sample = {
    prize: known.sample.prize,
    description: known.sample.description,
    winnerCount: 2,
    participants: 37,
    winners: known.sample.winners,
    host: known.sample.host,
    server: known.sample.server,
    bonusRoles: showsRoles ? roles : [],
    coins: withRewards ? 250 : 0,
    xp: withRewards ? 100 : 0,
    item: '',
    needValidation: false,
    endsAt: sampleEnd,
    ...contest,
  };
  const body = look.descriptionTemplate ?? '';
  // Like the bot: a body with no place for the roles with more chances gets
  // them after it.
  const withRoles = sample.bonusRoles.length > 0 && !body.includes('{bonusRoles}') ? `${body}\n{bonusRoles}` : body;
  const title = filled(look.titleTemplate, sample);
  const footer = filled(look.footerTemplate, sample);

  part('title').replaceChildren(shown(look.titleTemplate, sample));
  part('title').hidden = !title;
  const hasThumbnail = picture(part('thumbnail'), look.thumbnailUrl);
  part('title').parentElement.hidden = !title && !hasThumbnail;
  part('body').replaceChildren(shown(withRoles, sample));
  picture(part('image'), look.imageUrl);
  part('footer').replaceChildren(shown(look.footerTemplate, sample));
  part('footer').hidden = !footer;
  part('rule').hidden = !footer;
  holder.querySelector('.giveaway-preview__container').style.setProperty('--giveaway-accent', look.embedColorActive);
  const button = part('button');
  button.className = `giveaway-preview__button giveaway-preview__button--${(look.joinButtonStyle ?? 'PRIMARY').toLowerCase()}`;
  button.replaceChildren(...emoji(look.joinButtonEmoji), look.joinButtonLabel ?? '');
}

document.addEventListener('error', ({ target }) => {
  if (target instanceof Element && target.matches('[data-announcement] img')) target.hidden = true;
}, { capture: true });

/**
 * Unfolds the announcement of the line of `button`, or folds it back. One at a
 * time: two open bring back the scrolling the list avoids. Answers the holder
 * to draw in, if it was unfolded.
 */
export function unfold(button) {
  const row = button.closest('li');
  const opens = button.getAttribute('aria-expanded') !== 'true';
  for (const other of row.parentElement.children) {
    other.querySelector('[data-unfolds]').setAttribute('aria-expanded', String(other === row && opens));
    other.querySelector('[data-unfolded]').hidden = other !== row || !opens;
  }
  return opens ? row.querySelector('[data-announcement]') : null;
}
