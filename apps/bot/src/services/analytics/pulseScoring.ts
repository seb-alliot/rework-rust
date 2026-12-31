/**
 * Modèle de scoring du Pulse - fonctions pures, sans I/O.
 *
 * Principes de calibration :
 *
 * 1. **Continuité.** Toutes les courbes sont monotones et continues : on passe
 *    par une saturation `x / (x + k)`, où `k` est la valeur qui vaut 50/100.
 *
 * 2. **Dénominateur humain.** Les ratios sont rapportés à `totalHumans`, pas à
 *    `totalMembers` : les bots ne postent pas, ne partent pas et ne se font pas
 *    sanctionner.
 *
 * 3. **Relatif à soi-même, à jour de semaine égal.** L'activité est comparée à
 *    la médiane des 28 derniers jours du serveur, et de préférence à la médiane
 *    des *mêmes jours de la semaine* : un mardi se juge face aux mardis. Sans
 *    cela, un serveur qui vit le week-end perdait des points chaque lundi.
 *
 * 4. **Repères ajustés à la taille.** La part de membres actifs baisse
 *    naturellement quand un serveur grandit (loi de puissance bien connue des
 *    communautés en ligne). Les repères absolus suivent `(humains / 100)^-0,3` :
 *    12 % d'actifs « moyens » à 100 humains, ~6 % à 1 000, ~24 % à 10.
 *
 * 5. **Facteurs explicables.** Chaque sous-score est la moyenne pondérée de
 *    facteurs mesurés (messages par humain, taux de réponse, toxicité…). Un
 *    facteur sans donnée (pas de tickets, AegisAI éteint, serveur sans vocal) est
 *    retiré et les poids restants sont renormalisés : on ne note pas ce qui
 *    n'existe pas. Chaque facteur porte son `impact` sur le score global, en
 *    points par rapport à une note neutre de 50 : c'est ce que le dashboard
 *    affiche dans « ce qui fait monter / baisser le score ».
 */

export type PulseDimension = 'activity' | 'engagement' | 'growth' | 'moderation' | 'health';

export type PulseFactorKey =
  | 'messages'
  | 'voice'
  | 'participation'
  | 'voiceParticipation'
  | 'depth'
  | 'stickiness'
  | 'responses'
  | 'netGrowth'
  | 'churn'
  | 'sanctions'
  | 'toxicity'
  | 'channels'
  | 'ticketResolution'
  | 'ticketBacklog';

export interface PulseFactor {
  key: PulseFactorKey;
  dimension: PulseDimension;
  /** Note du facteur, 0-100. */
  score: number;
  /** Part du facteur dans son sous-score, après retrait des facteurs absents. */
  weight: number;
  /** Points gagnés (+) ou perdus (−) sur le score global face à une note de 50. */
  impact: number;
  /** Valeur mesurée (ratio, taux ou volume selon le facteur). */
  value: number;
  /** Ce qui vaut « normal » pour ce serveur, à la même échelle que `value`. */
  reference: number | null;
  /** `server` : habitude du serveur ; `typical` : repère générique ajusté à la taille. */
  referenceKind: 'server' | 'typical';
}

export type AlertSeverity = 'info' | 'warning' | 'danger' | 'success';

export interface PulseAlert {
  /** Catégorie historique, conservée pour compatibilité. */
  type: string;
  /** Identifiant stable, utilisé pour traduire côté client. */
  code: string;
  severity: AlertSeverity;
  /** Paramètres d'interpolation du message traduit. */
  params?: Record<string, number | string>;
  /** Rendu français pré-calculé (fallback pour le bot et le MCP). */
  message: string;
}

/** Version du modèle : à incrémenter dès qu'un calcul change, le cron recalcule l'historique. */
export const PULSE_MODEL_VERSION = 2;
