import { describe, expect, test } from 'bun:test';
import {
  extractCustomEmojis,
  extractUnicodeEmojis,
  normalizeUnicodeEmoji,
} from '../../services/moderation/emojiBanService.js';

describe('emojis interdits : extraction', () => {
  test('emojis personnalisés, animés compris, sans doublon', () => {
    const found = extractCustomEmojis('salut <:kek:123456789012345678> <a:dance:223456789012345678> <:kek:123456789012345678>');
    expect(found).toEqual([
      { id: '123456789012345678', name: 'kek', animated: false },
      { id: '223456789012345678', name: 'dance', animated: true },
    ]);
  });

  test('emojis natifs : teinte de peau et sélecteur ignorés, séquences ZWJ et drapeaux entiers', () => {
    const found = extractUnicodeEmojis('ok 👍🏽 ❤️ 👨‍👩‍👧 🇫🇷 1️⃣ texte 123 <:kek:123456789012345678>');
    expect(found).toEqual(['👍', '❤', '👨‍👩‍👧', '🇫🇷', '1⃣']);
  });

  test('la clé d\'une règle correspond à celle du message', () => {
    expect(normalizeUnicodeEmoji('👍🏿')).toBe(normalizeUnicodeEmoji('👍'));
  });
});
