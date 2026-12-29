/**
 * Hiérarchie des rôles vue par Kotbo : quels rôles il ne peut ni donner, ni
 * retirer, et quels détenteurs il ne peut pas sanctionner, avec la raison.
 * Sert l'écran « Hiérarchie » du dashboard et l'alerte de `/role info`.
 */

/**
 * - `above_bot`   : placé au-dessus du rôle le plus haut de Kotbo ;
 * - `bot_top_role`: c'est le rôle le plus haut de Kotbo (même rang = hors d'atteinte) ;
 * - `bot_managed` : rôle d'un bot, posé par Discord ;
 * - `booster`     : rôle Server Booster, posé par Discord ;
 * - `integration` : rôle d'une intégration (Twitch, abonnements…).
 */
export type HierarchyReason = 'above_bot' | 'bot_top_role' | 'bot_managed' | 'booster' | 'integration';

export type RoleLike = {
  id: string;
  position: number;
  managed: boolean;
  tags: { botId?: string | null; premiumSubscriberId?: null | true; integrationId?: string | null } | null;
};

/** Raisons pour lesquelles Kotbo ne peut pas donner ou retirer ce rôle (vide = il peut). */
export function roleBlockReasons(role: RoleLike, botTop: { id: string; position: number }): HierarchyReason[] {
  const reasons: HierarchyReason[] = [];
  if (role.id === botTop.id) reasons.push('bot_top_role');
  else if (role.position > botTop.position) reasons.push('above_bot');
  if (role.managed) {
    if (role.tags?.botId) reasons.push('bot_managed');
    else if (role.tags?.premiumSubscriberId === null || role.tags?.premiumSubscriberId === true) reasons.push('booster');
    else reasons.push('integration');
  }
  return reasons;
}

export type HierarchyBlockedRole = {
  id: string;
  name: string;
  color: number;
  position: number;
  memberCount: number;
  reasons: HierarchyReason[];
  /** Ses détenteurs sont hors d'atteinte des sanctions de Kotbo. */
  blocksSanctions: boolean;
};

export type RoleHierarchyReport = {
  bot: { roleId: string; roleName: string; position: number } | null;
  missing: { manageRoles: boolean; ban: boolean; kick: boolean; timeout: boolean };
  blocked: HierarchyBlockedRole[];
  /** Membres en cache dont le rôle le plus haut est au moins au niveau de Kotbo (propriétaire inclus). */
  unsanctionableMembers: number;
  membersComplete: boolean;
};

