/** Fils automatiques : écrit les configurations. Le bot Rust les relit et ouvre les fils. */

import prisma from '../../utils/db.js';
import { cache } from '../../utils/cache.js';

/**
 * À appeler après toute écriture. Recalcule au passage le miroir
 * `guild.autoThreadChannels`, que la vue par salon et l'état du serveur lisent.
 */
async function invalidateAutoThreadConfigs(guildId: string): Promise<void> {
  const rows = await prisma.autoThreadConfig.findMany({
    where: { guildId, enabled: true },
    select: { channelId: true },
    distinct: ['channelId'],
  });
  await prisma.guild.update({
    where: { id: guildId },
    data: { autoThreadChannels: rows.map((row) => row.channelId) },
  }).catch(() => null);
  await cache.delete(`guild:${guildId}:config`);
}

/**
 * Active ou coupe les fils d'un salon sans passer par l'éditeur : vue par
 * salon, modèles de serveur. Allumer crée une configuration par défaut si le
 * salon n'en a aucune et réactive les siennes sinon ; éteindre les désactive
 * toutes sans les supprimer, pour qu'un rallumage retrouve les réglages.
 */
async function setAutoThreadChannel(guildId: string, channelId: string, enabled: boolean): Promise<void> {
  const existing = await prisma.autoThreadConfig.count({ where: { guildId, channelId } });
  if (enabled && existing === 0) {
    await prisma.autoThreadConfig.create({ data: { guildId, channelId, namingMode: 'first_line' } });
  } else {
    await prisma.autoThreadConfig.updateMany({ where: { guildId, channelId }, data: { enabled } });
  }
  await invalidateAutoThreadConfigs(guildId);
}

/**
 * Aligne les salons armés sur une liste complète (ancien format de l'API :
 * une liste de salons). Un salon ajouté reçoit une configuration par défaut,
 * un salon retiré voit les siennes désactivées, pas supprimées.
 */
export async function reconcileAutoThreadChannels(
  guildId: string,
  channelIds: string[],
  isValidChannel: (channelId: string) => boolean,
): Promise<void> {
  const wanted = new Set(channelIds);
  const current = await prisma.autoThreadConfig.findMany({
    where: { guildId, enabled: true },
    select: { channelId: true },
    distinct: ['channelId'],
  });
  const armed = new Set(current.map((row) => row.channelId));
  for (const channelId of wanted) {
    if (!armed.has(channelId) && isValidChannel(channelId)) await setAutoThreadChannel(guildId, channelId, true);
  }
  for (const channelId of armed) {
    if (!wanted.has(channelId)) await setAutoThreadChannel(guildId, channelId, false);
  }
}
