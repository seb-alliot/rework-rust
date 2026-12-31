import { type Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { isAutoGrantableRole } from '../../../utils/adminLockPermissions.js';
import { expectBotRoleChange } from './roleEcho.js';
import { logger } from '../../../utils/logger.js';

/**
 * Retrait des rôles donnés pour une durée par l'action « Donner un rôle
 * temporaire ». Un balayage à la minute plutôt qu'un minuteur par rôle : il
 * survit aux redémarrages, et rattrape tout seul les échéances manquées.
 */

/**
 * Rôle donné par le bot sans intervention du staff (récompense de quête,
 * anniversaire), éventuellement pour une durée : l'échéance est alors confiée
 * au balayage ci-dessus.
 */
export async function grantAutomaticRole(
  client: Client,
  guildId: string,
  userId: string,
  roleId: string,
  { durationHours, reason }: { durationHours?: number; reason: string },
): Promise<void> {
  const guild = client.guilds.cache.get(guildId);
  if (!guild) return;
  const role = guild.roles.cache.get(roleId);
  if (!role) return;
  // Le bot ne donne jamais de lui-même un rôle Administrateur, et ne peut poser qu'un rôle
  // situé sous le sien.
  if (!isAutoGrantableRole(role) || !role.editable) {
    logger.warn('Roles', `Rôle ${role.name} non attribuable automatiquement sur ${guildId}.`);
    return;
  }

  const member = await guild.members.fetch(userId).catch(() => null);
  if (!member) return;

  const key = { guildId, userId, roleId };
  const existing = durationHours
    ? await prisma.workflowTemporaryRole.findUnique({ where: { guildId_userId_roleId: key } })
    : null;

  // Un rôle déjà porté sans trace d'une attribution temporaire vient de quelqu'un d'autre :
  // le retirer à l'échéance le reprendrait à tort.
  if (durationHours && !existing && member.roles.cache.has(roleId)) return;

  if (durationHours) {
    const requested = new Date(Date.now() + durationHours * 3_600_000);
    const expiresAt = existing && existing.expiresAt > requested ? existing.expiresAt : requested;
    // L'échéance s'écrit avant le rôle : dans l'ordre inverse, une panne entre les deux
    // laisserait un rôle que personne ne retirerait.
    await prisma.workflowTemporaryRole.upsert({
      where: { guildId_userId_roleId: key },
      create: { ...key, expiresAt },
      update: { expiresAt, attempts: 0 },
    });
  }

  if (member.roles.cache.has(roleId)) return;
  const forget = expectBotRoleChange(guildId, userId, roleId, 'added', null);
  try {
    await member.roles.add(role, reason);
  } catch (error) {
    forget();
    if (durationHours && !existing) await prisma.workflowTemporaryRole.deleteMany({ where: key }).catch(() => null);
    throw error;
  }
}
