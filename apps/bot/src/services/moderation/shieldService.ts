/**
 * shieldService.ts - Shield, le niveau d'alerte du serveur.
 *
 * Cinq niveaux, du 5 (« Tout va bien ») au 1 (« Catastrophe »). Chaque niveau
 * applique un ensemble de mesures, cumulatives en descendant :
 *
 *   5  vérification Discord moyenne
 *   4  captcha activé s'il est configuré, sinon vérification élevée
 *   3  vérification maximale, captcha pour tous les arrivants, MP fermés
 *   2  + captcha gelé (les arrivants attendent) ; sans captcha, mode raid
 *   1  + verrouillage du serveur (@everyone ne peut plus écrire ni parler)
 *
 * Le niveau ne change jamais seul. Shield mémorise ce qu'il a lui-même activé
 * (shieldState) : remonter vers 5 ne défait que ça, jamais ce que le staff
 * avait activé à la main avant l'alerte.
 */

import * as m from '../../lib/paraglide/messages.js';
import {
  type BotLocale,
} from '../../utils/i18n.js';

export type ShieldLevel = 1 | 2 | 3 | 4 | 5;

type ShieldLevelMeta = { name: string; emoji: string; color: number; summary: string };

/** Nom, emoji, couleur et résumé d'un niveau Shield dans la langue demandée. */
export function shieldLevelMeta(level: ShieldLevel, locale: BotLocale): ShieldLevelMeta {
  switch (level) {
    case 5: return { name: m.x8_shield_l5_name({}, { locale }), emoji: '🔵', color: 0x3b82f6, summary: m.x8_shield_l5_summary({}, { locale }) };
    case 4: return { name: m.x8_shield_l4_name({}, { locale }), emoji: '🟢', color: 0x22c55e, summary: m.x8_shield_l4_summary({}, { locale }) };
    case 3: return { name: m.x8_shield_l3_name({}, { locale }), emoji: '🟡', color: 0xeab308, summary: m.x8_shield_l3_summary({}, { locale }) };
    case 2: return { name: m.x8_shield_l2_name({}, { locale }), emoji: '🔴', color: 0xef4444, summary: m.x8_shield_l2_summary({}, { locale }) };
    case 1: return { name: m.x8_shield_l1_name({}, { locale }), emoji: '⚪', color: 0xf5f5f5, summary: m.x8_shield_l1_summary({}, { locale }) };
  }
}

/** Version française, conservée pour les appelants qui n'ont pas encore de langue. */
export const SHIELD_LEVELS: Record<ShieldLevel, ShieldLevelMeta> = {
  5: shieldLevelMeta(5, 'fr'),
  4: shieldLevelMeta(4, 'fr'),
  3: shieldLevelMeta(3, 'fr'),
  2: shieldLevelMeta(2, 'fr'),
  1: shieldLevelMeta(1, 'fr'),
};

