/**
 * Regles et textes des convocations. Fichier sans dependance : la commande
 * /convoquer le charge au demarrage sans tirer le service (qui depend des
 * sanctions, donc indirectement du registre des commandes).
 */

export const EXPIRY_ACTIONS = ['ALERT', 'WARN', 'TIMEOUT', 'NONE'] as const;
export type ExpiryAction = (typeof EXPIRY_ACTIONS)[number];
