/** Classement RP d'une guilde. Le bot Rust tient le global. */

import { rankedProgress, streakFlames, type RankedLadderEntry } from '@kotbo/shared';
import { prismaRead } from '../../../utils/db.js';
import { getGuildLadder } from './rankedConfigService.js';

export type RankedLeaderboardEntry = {
  rank: number;
  userId: string;
  rp: number;
  tier: RankedLadderEntry;
  streakDays: number;
  flames: number;
  percent: number;
};

export async function getRankedLeaderboard(guildId: string, limit = 10, offset = 0): Promise<RankedLeaderboardEntry[]> {
  const ladder = await getGuildLadder(guildId);

  const members = await prismaRead.rankedMember.findMany({
    where: { guildId, rp: { gt: 0 } },
    orderBy: [{ rp: 'desc' }, { userId: 'asc' }],
    take: Math.min(100, Math.max(1, limit)),
    skip: Math.max(0, offset),
    select: { userId: true, rp: true, streakDays: true },
  });

  return members.map((member, index) => {
    const progress = rankedProgress(member.rp, ladder);
    return {
      rank: offset + index + 1,
      userId: member.userId,
      rp: member.rp,
      tier: progress.current,
      streakDays: member.streakDays,
      flames: streakFlames(member.streakDays),
      percent: progress.percent,
    };
  });
}
