import { prismaRead } from '../../utils/db.js';

export async function getEvaluationsDashboardData(guildId: string) {
  const [evaluations, staffMembers] = await Promise.all([
    prismaRead.staffEvaluation.findMany({
      where: { guildId },
      orderBy: { periodEnd: 'desc' },
      take: 100,
    }),
    prismaRead.staffMember.findMany({
      where: { guildId },
      select: { userId: true, displayName: true },
    }),
  ]);

  const latestByStaff = new Map<string, typeof evaluations[0]>();
  for (const ev of evaluations) {
    if (!latestByStaff.has(ev.staffUserId)) {
      latestByStaff.set(ev.staffUserId, ev);
    }
  }

  const averageScore = evaluations.length > 0
    ? Math.round(evaluations.reduce((sum, e) => sum + e.overallScore, 0) / evaluations.length)
    : 0;

  return {
    evaluations,
    latestByStaff: Array.from(latestByStaff.values()),
    staffMembers,
    averageScore,
  };
}
