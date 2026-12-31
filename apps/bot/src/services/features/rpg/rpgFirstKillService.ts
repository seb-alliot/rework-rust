/**
 * Premier vainqueur d'une créature sur un serveur.
 *
 * Le record s'écrit pour toute créature, prime ou non : c'est lui qui dit, dans le bestiaire
 * et au dashboard, qui a ouvert la voie. La prime et l'annonce n'en sont que des options.
 */

import { type Client, type Guild, type Role } from 'discord.js';
import { roleGrantsAdministrator } from '../../../utils/adminLockPermissions.js';
import prisma from '../../../utils/db.js';
import { resolveGuildLocale, type BotLocale } from '../../../utils/i18n.js';
import * as m from '../../../lib/paraglide/messages.js';

export type FirstKillResult = {
  coins: number;
  xp: number;
  itemName: string | null;
  itemEmoji: string | null;
  /** Points réellement versés : zéro si le joueur n'a ni clan ni guilde. */
  teamPoints: number;
  toGuild: boolean;
  /** Rôle réellement attribué, `null` s'il n'y en avait pas ou s'il a été refusé. */
  roleId: string | null;
  /** Titre ajouté à la collection du joueur. */
  titleName: string | null;
};

export type FirstKillRecord = { userId: string; createdAt: Date };

/**
 * Pourquoi un rôle ne peut pas être offert, ou `null` s'il peut l'être.
 *
 * Le rôle part vers un joueur quelconque, sans validation humaine au moment du versement :
 * un rôle qui donne la permission Administrateur est donc refusé d'office, et le verrou
 * d'administration n'a pas à entrer en jeu.
 */
export function firstKillRoleProblem(guild: Guild, role: Role | undefined | null, locale: BotLocale = 'fr'): string | null {
  if (!role) return m.x5_firstkill_role_missing({}, { locale });
  if (role.id === guild.id) return m.x5_firstkill_role_everyone({}, { locale });
  if (role.managed) return m.x5_firstkill_role_managed({}, { locale });
  if (roleGrantsAdministrator(role.permissions.bitfield)) {
    return m.x5_firstkill_role_admin({}, { locale });
  }
  if (!role.editable) return m.x5_firstkill_role_not_editable({}, { locale });
  return null;
}

/** Contrôle d'un rôle au moment de régler la prime, depuis le dashboard ou MCP. */
export async function assertFirstKillRole(client: Client, guildId: string, roleId: string | null | undefined): Promise<void> {
  if (!roleId) return;
  const guild = client.guilds.cache.get(guildId) ?? await client.guilds.fetch(guildId).catch(() => null);
  const locale = await resolveGuildLocale(guildId);
  if (!guild) throw new Error(m.x5_guild_not_found({}, { locale }));
  const role = guild.roles.cache.get(roleId) ?? await guild.roles.fetch(roleId).catch(() => null);
  const problem = firstKillRoleProblem(guild, role, locale);
  if (problem) throw new Error(problem);
}

/**
 * Efface le record d'une créature : son prochain vainqueur redevient le premier, et touche
 * la prime. Ce que l'ancien vainqueur a reçu lui reste acquis.
 */
export async function clearFirstKill(guildId: string, monsterName: string): Promise<FirstKillRecord | null> {
  const record = await getFirstKill(guildId, monsterName);
  if (!record) return null;
  await prisma.rpgMonsterFirstKill.deleteMany({ where: { guildId, monsterName } });
  return record;
}

export async function getFirstKill(guildId: string, monsterName: string): Promise<FirstKillRecord | null> {
  return prisma.rpgMonsterFirstKill.findUnique({
    where: { guildId_monsterName: { guildId, monsterName } },
    select: { userId: true, createdAt: true },
  });
}

/** Premiers vainqueurs du serveur, par nom de créature. */
export async function listFirstKills(guildId: string): Promise<Map<string, FirstKillRecord>> {
  const rows = await prisma.rpgMonsterFirstKill.findMany({
    where: { guildId },
    select: { monsterName: true, userId: true, createdAt: true },
  });
  return new Map(rows.map((row) => [row.monsterName, { userId: row.userId, createdAt: row.createdAt }]));
}
