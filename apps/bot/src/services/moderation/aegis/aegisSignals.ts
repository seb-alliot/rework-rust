/**
 * Décisions et signaux du module, sans effet de bord : ce qu'il faut faire
 * d'une note de toxicité, et les trois détecteurs dérivés (escalade d'un
 * salon, harcèlement d'un membre, détresse). Les effets (suppression,
 * alertes, mode lent) vivent dans aegisActions.ts.
 *
 * Tout tient en mémoire : un seul process bot, et ces fenêtres se comptent en
 * minutes. Un redémarrage remet les compteurs à zéro, ce qui est sans gravité.
 */

export type ToxicDecision = 'auto' | 'review' | 'none';

/**
 * Au-dessus du seuil automatique le bot agit seul, sauf :
 * - si la note arrive en retard : supprimer un message vieux de plusieurs
 *   minutes déroute le salon ;
 * - si l'auteur est exempté (administrateur, rôle ou salon exempté) : il est
 *   noté comme tout le monde, mais c'est le staff qui tranche.
 */
export function decideToxicity(
  toxicity: number,
  thresholds: { reviewThreshold: number; autoThreshold: number },
  late: boolean,
  exempt = false,
): ToxicDecision {
  const points = toxicity * 100;
  if (points >= thresholds.autoThreshold) return late || exempt ? 'review' : 'auto';
  if (points >= thresholds.reviewThreshold) return 'review';
  return 'none';
}

// ── Blocs de conversation (sujets) ──────────────────────────────────────────
// kotopic lit un échange, pas un message : « A: … / B: … », 10 messages au plus
// à l'entraînement, et seuls ses 128 premiers tokens (~450 caractères).
