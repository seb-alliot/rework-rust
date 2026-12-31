/**
 * Apparence du message de bienvenue : tirage du texte, boutons, fond de la carte.
 * La palette et le dessin de la carte vivent dans `@kotbo/shared/welcomeCard`.
 *
 * Fonctions pures, sans discord.js ni base : testables directement.
 */

export const WELCOME_LAYOUTS = ['TEXT', 'EMBED', 'V2'] as const;
const CARD_BACKGROUNDS = ['KOTBO', 'LIGHT', 'DARK', 'CUSTOM'] as const;
export type CardBackground = (typeof CARD_BACKGROUNDS)[number];

export const MAX_WELCOME_TEXTS = 10;
export function normalizeCardBackground(value: unknown): CardBackground {
  return CARD_BACKGROUNDS.includes(value as CardBackground) ? (value as CardBackground) : 'KOTBO';
}

/** `#rrggbb` uniquement : la valeur finit dans un fillStyle de canvas. */
export function normalizeHexColor(value: unknown): string | null {
  return typeof value === 'string' && /^#[0-9a-f]{6}$/i.test(value.trim()) ? value.trim().toLowerCase() : null;
}

export { cardPalette, type CardPalette } from '@kotbo/shared/welcomeCard';
