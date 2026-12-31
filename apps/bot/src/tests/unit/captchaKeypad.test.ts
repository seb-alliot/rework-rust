import { describe, expect, test } from 'bun:test';
import {
  KEYPAD_ALPHABET,
  KEYPAD_CODE_LENGTH,
  KEYPAD_SIZE,
  buildKeypad,
  generateKeypadCode,
} from '../../services/moderation/captchaKeypad.js';

describe('pavé du captcha', () => {
  test('le code a la bonne longueur et ne prend que des symboles sans ambiguïté', () => {
    for (let i = 0; i < 50; i++) {
      const code = generateKeypadCode();
      expect(code).toHaveLength(KEYPAD_CODE_LENGTH);
      for (const ch of code) expect(KEYPAD_ALPHABET).toContain(ch);
    }
  });

  test('le pavé contient chaque symbole du code, sans doublon', () => {
    for (let i = 0; i < 50; i++) {
      const code = generateKeypadCode();
      const pad = buildKeypad(code);
      expect(pad).toHaveLength(KEYPAD_SIZE);
      expect(new Set(pad).size).toBe(KEYPAD_SIZE);
      for (const ch of code) expect(pad).toContain(ch);
    }
  });

  test('un code aux symboles répétés garde un pavé complet', () => {
    const pad = buildKeypad('AAAAA');
    expect(pad).toHaveLength(KEYPAD_SIZE);
    expect(pad).toContain('A');
  });

  test('le pavé est re-mélangé d\'un tirage à l\'autre', () => {
    const code = 'ABCDE';
    const layouts = new Set(Array.from({ length: 20 }, () => buildKeypad(code)));
    expect(layouts.size).toBeGreaterThan(1);
  });
});
