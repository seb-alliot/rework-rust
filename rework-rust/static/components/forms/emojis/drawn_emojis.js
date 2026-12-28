// How the panel of `emojis.js` draws an emoji, finds it, and keeps those picked last.
const MOST_RECENT = 16;
// Shared with the Svelte dashboard.
const RECENT = 'kotbo:emoji-recents';

export const filled = (written, values) => written.replace(/\{(\w+)\}/g, (_, name) => values[name]);
// NFD leaves « œ » and « æ » whole. The catalogue is written the same way.
export const plain = (written) => written.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().replace(/œ/g, 'oe').replace(/æ/g, 'ae').trim();

export function imageOf(value) {
  const [, moves, name, id] = value.match(/^<(a?):(\w+):(\d+)>$/) ?? [];
  return id && { image: `https://cdn.discordapp.com/emojis/${id}.${moves ? 'gif' : 'png'}?size=64`, name: `:${name}:` };
}

export function drawn({ value, image, name }) {
  return image ? Object.assign(new Image(), { src: image, alt: name, loading: 'lazy' }) : value;
}

export const readRecent = () => {
  try {
    const kept = JSON.parse(localStorage.getItem(RECENT) ?? '[]');
    return Array.isArray(kept) ? kept : [];
  } catch {
    return [];
  }
};

export function keepRecent({ id, value, name }) {
  const kept = id ? { kind: 'custom', id, name } : { kind: 'unicode', unicode: value, label: name };
  const isSame = (other) => (id ? other.id === id : other.unicode === value);
  try {
    localStorage.setItem(RECENT, JSON.stringify([kept, ...readRecent().filter((other) => !isSame(other))].slice(0, MOST_RECENT)));
  } catch {
    // The browser keeps nothing: there is no recent emoji.
  }
}
