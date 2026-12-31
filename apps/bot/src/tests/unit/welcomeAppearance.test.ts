import { describe, expect, test } from 'bun:test';
import {
  cardPalette,
  normalizeHexColor,
} from '../../services/features/welcomeAppearance.js';

describe('fond de la carte', () => {
  test('couleur personnalisée : #rrggbb seulement', () => {
    expect(normalizeHexColor('#AABBCC')).toBe('#aabbcc');
    expect(normalizeHexColor('red')).toBeNull();
    expect(normalizeHexColor('#abc')).toBeNull();
  });

  test('le texte suit la clarté du fond', () => {
    expect(cardPalette('LIGHT', null).title).toBe('#111827');
    expect(cardPalette('DARK', null).title).toBe('#ffffff');
    expect(cardPalette('CUSTOM', '#ffffff').title).toBe('#111827');
    expect(cardPalette('CUSTOM', '#101010').title).toBe('#ffffff');
    expect(cardPalette('CUSTOM', null).from).toBe('#0b0e14');
  });
});

describe('variable {user.created}', () => {
  test('rend la date de création du compte en horodatage Discord', async () => {
    const { resolvePlaceholders } = await import('../../utils/placeholders.js');
    const member = { id: '42', displayName: 'Lou', user: { username: 'lou', createdTimestamp: 1_700_000_000_000 } };
    expect(resolvePlaceholders('Compte créé le {user.created}', { guild: {} as never, member })).toBe('Compte créé le <t:1700000000:D>');
  });
});
