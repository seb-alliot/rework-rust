/**
 * Panneaux de discussion : publie le message à boutons, ouvre les fils après
 * le formulaire et applique les actions de leur propriétaire.
 *
 * Calqué sur le vocal temporaire : le membre qui ouvre le fil en devient
 * propriétaire, peut le confier à des membres de confiance, le transférer, et
 * un autre peut le réclamer quand il a disparu. Les règles de forme (boutons,
 * nom, message de départ) vivent dans @kotbo/shared.
 *
 * Le bot crée les fils : Discord ne laisse donc que les modérateurs (Gérer les
 * fils) les administrer. Chaque action passe par ici, qui vérifie les droits
 * du membre avant d'agir au nom du bot.
 */

// ── Droits sur un fil ───────────────────────────────────────────────────────

export const THREAD_ACTIONS = [
  'rename', 'close', 'reopen', 'lock', 'unlock', 'slowmode', 'pin', 'tags', 'resolve',
  'add', 'remove', 'ban', 'unban', 'trust', 'untrust', 'transfer', 'claim',
] as const;
export type ThreadAction = (typeof THREAD_ACTIONS)[number];
