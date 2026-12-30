/**
 * Lecture et purge du journal des erreurs du bot (`BotErrorLog`, alimenté par `utils/errorCapture`).
 *
 * Une même panne se répète à chaque message ou à chaque tour de cron : la
 * liste brute des cinquante dernières lignes montrait cinquante fois la même
 * erreur et masquait les autres. On lit donc par groupe (même message, même
 * source), puis les occurrences d'un groupe page par page, pile comprise.
 *
 * Un groupe est désigné par l'identifiant d'une de ses lignes plutôt que par
 * son message : un message d'erreur peut être très long, et n'a rien à faire
 * dans une URL.
 */
import prisma from '../../utils/db.js';

export interface ErrorGroupKey {
  message: string;
  source: string | null;
}

const STATS_SOURCES = 6;

/** Erreurs par jour et par source sur la durée conservée, et groupes apparus depuis le démarrage. */
export async function getErrorStats() {
  const startedAt = new Date(Date.now() - process.uptime() * 1000);
  const [days, sources, fresh] = await Promise.all([
    prisma.$queryRaw<{ date: string; count: number }[]>`
      SELECT to_char("createdAt", 'YYYY-MM-DD') AS date, count(*)::int AS count
      FROM bot_error_logs GROUP BY 1 ORDER BY 1`,
    prisma.botErrorLog.groupBy({ by: ['source'], _count: { _all: true }, orderBy: { _count: { source: 'desc' } }, take: STATS_SOURCES }),
    prisma.botErrorLog.groupBy({
      by: ['message', 'source'],
      having: { createdAt: { _min: { gte: startedAt } } },
      orderBy: { message: 'asc' },
    }),
  ]);
  return {
    days,
    sources: sources.map((row) => ({ source: row.source, count: row._count._all })),
    newSinceStart: fresh.length,
    startedAt,
  };
}

/** Message et source du groupe auquel appartient la ligne, ou `null` si elle a été purgée. */
export function resolveErrorGroup(id: string): Promise<ErrorGroupKey | null> {
  return prisma.botErrorLog.findUnique({ where: { id }, select: { message: true, source: true } });
}

