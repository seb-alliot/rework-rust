import { prismaRead } from '../../utils/db.js';

export async function getChannelHealthDashboardData(guildId: string) {
  const [config, alerts, recentAlerts, archives] = await Promise.all([
    prismaRead.channelHealthConfig.findUnique({ where: { guildId } }),
    prismaRead.channelHealthAlert.findMany({
      where: { guildId, status: 'PENDING' },
      orderBy: { createdAt: 'desc' },
      take: 50,
    }),
    prismaRead.channelHealthAlert.findMany({
      where: { guildId },
      orderBy: { createdAt: 'desc' },
      take: 100,
    }),
    prismaRead.channelHealthArchive.findMany({
      where: { guildId, restoredAt: null },
      orderBy: { archivedAt: 'desc' },
      take: 100,
      select: { channelId: true, channelName: true, archivedAt: true },
    }),
  ]);

  return { config, pendingAlerts: alerts, history: recentAlerts, archives };
}
