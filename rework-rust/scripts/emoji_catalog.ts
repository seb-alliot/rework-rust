// Writes `static/data/emojis/{fr,en}.json`, the catalogue of the emoji picker,
// from `emojibase-data` (MIT), a dependency of the Svelte dashboard:
//   bun scripts/emoji_catalog.ts
// A group is {key, label, icon, emojis: [[emoji, name, words to search]]}.
import { mkdir } from 'node:fs/promises';

const ICONS: Record<string, string> = {
  'smileys-emotion': '😀', 'people-body': '👋', 'animals-nature': '🐱', 'food-drink': '🍏', 'travel-places': '🚗',
  activities: '⚽', objects: '💡', symbols: '❤️', flags: '🏁',
};
type Emoji = { unicode: string; label: string; group?: number; order?: number; tags?: string[] };
type Group = { key: string; message: string; order: number };

const root = `${import.meta.dir}/..`;
// The same as in `emojis.js`: NFD leaves « œ » and « æ » whole.
const plain = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().replace(/œ/g, 'oe').replace(/æ/g, 'ae').trim();

await mkdir(`${root}/static/data/emojis`, { recursive: true });
for (const lang of ['fr', 'en']) {
  const read = (name: string) => Bun.file(`${root}/../node_modules/emojibase-data/${lang}/${name}.json`).json();
  const emojis: Emoji[] = await read('compact');
  const { groups }: { groups: Group[] } = await read('messages');
  const catalog = groups.filter(({ key }) => ICONS[key]).sort((a, b) => a.order - b.order).map(({ key, message, order }) => ({
    key,
    label: message.charAt(0).toUpperCase() + message.slice(1),
    icon: ICONS[key],
    emojis: emojis.filter(({ group }) => group === order).sort((a, b) => (a.order ?? 0) - (b.order ?? 0))
      .map(({ unicode, label, tags = [] }) => [unicode, label, plain(`${label} ${tags.join(' ')}`)]),
  }));
  await Bun.write(`${root}/static/data/emojis/${lang}.json`, JSON.stringify(catalog));
}
