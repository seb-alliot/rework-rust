/**
 * La Tour de clan : accès base, ouverture et clôture hebdomadaires.
 *
 * Les clans sont ceux du serveur (rôles Discord), quel que soit le mode d'équipe du RPG :
 * les guildes RPG n'y ont aucune part, et leurs raids ou leur XP n'en sont pas touchés.
 * Les ascensions elles-mêmes passent par le moteur de la Tour (voir `rpgTowerService.ts`,
 * mode CLAN) ; ce module ne connaît que la semaine, les conquêtes et les points.
 */

import { Prisma } from '@prisma/client';
import prisma from '../../../utils/db.js';
import { resolveGuildTimezone } from '../../../utils/timezone.js';
import { planNextRaidWindow } from './rpgRaidPolicy.js';
import { normalizeTowerFloors, readTowerFloorsCached, type TowerLayout } from './rpgTowerMap.js';
import {
  CLAN_TOWER_DEFAULTS,
  clanTowerBonus,
  clanTowerMilestonesValid,
  normalizeClanTowerSettings,
  rankClanTower,
  type ClanTowerSettings,
  type ClanTowerStanding,
} from './rpgClanTowerPolicy.js';
import { UserFacingError } from '../../../utils/userFacingError.js';

export type ClanTowerConfigView = ClanTowerSettings & { floors: TowerLayout[] };

export class ClanTowerError extends UserFacingError {
  constructor(message: string, readonly status: number) {
    super(message);
    this.name = 'ClanTowerError';
  }
}

export async function getClanTowerConfig(guildId: string): Promise<ClanTowerConfigView> {
  // Sans les étages : ils ne sont relus que s'ils ont changé depuis la dernière lecture.
  const row = await prisma.rpgClanTowerConfig.findUnique({ where: { guildId }, omit: { layouts: true } });
  if (!row) return { ...CLAN_TOWER_DEFAULTS, floors: [] };
  const floors = await readTowerFloorsCached(`clan:${guildId}`, row.floorsUpdatedAt, async () =>
    (await prisma.rpgClanTowerConfig.findUnique({ where: { guildId }, select: { layouts: true } }))?.layouts ?? []);
  return { ...normalizeClanTowerSettings(row as unknown as Record<string, unknown>), floors };
}

export async function saveClanTowerSettings(guildId: string, input: Record<string, unknown>): Promise<ClanTowerConfigView> {
  // Ramenés en silence à l'ancienne valeur, des paliers mal ordonnés feraient croire à un réglage enregistré.
  if (input.milestones !== undefined && !(Array.isArray(input.milestones) && clanTowerMilestonesValid(input.milestones))) {
    throw new ClanTowerError('Les trois paliers collectifs doivent être croissants : chacun au-dessus du précédent.', 400);
  }
  const data = normalizeClanTowerSettings(input, await getClanTowerConfig(guildId));
  await prisma.rpgClanTowerConfig.upsert({ where: { guildId }, update: data, create: { guildId, ...data } });
  return getClanTowerConfig(guildId);
}

/**
 * Enregistre les étages de la Tour de clan, au même format que ceux de la Tour. Aucun étage :
 * elle génère les siens. Une ascension en cours garde la carte de son étage.
 */
export async function saveClanTowerFloors(guildId: string, input: { floors?: unknown }): Promise<ClanTowerConfigView> {
  const normalized = normalizeTowerFloors(Array.isArray(input.floors) ? input.floors : []);
  if (!normalized.ok) throw new ClanTowerError(normalized.error, 400);
  const data = { layouts: normalized.value as unknown as Prisma.InputJsonValue, floorsUpdatedAt: new Date() };
  await prisma.rpgClanTowerConfig.upsert({ where: { guildId }, update: data, create: { guildId, ...data } });
  return getClanTowerConfig(guildId);
}

/** La Tour de clan ne s'ouvre que sur un serveur dont les clans sont actifs. */
export async function clansEnabled(guildId: string): Promise<boolean> {
  const guild = await prisma.guild.findUnique({ where: { id: guildId }, select: { clansEnabled: true } });
  return guild?.clansEnabled === true;
}

/**
 * Étages gravis au total par les membres de chaque clan pendant l'événement, tentatives en
 * cours comprises : c'est ce qui fait franchir les paliers collectifs. Une partie à l'étage
 * `floor` en a gravi `floor - 1`.
 */
export async function getClanTowerTotals(eventId: string): Promise<Map<string, number>> {
  const rows = await prisma.rpgTowerRun.groupBy({
    by: ['clanId'],
    where: { clanEventId: eventId, clanId: { not: null } },
    _sum: { floor: true },
    _count: { _all: true },
  });
  return new Map(rows.map((row) => [row.clanId!, Math.max(0, (row._sum.floor ?? 0) - row._count._all)]));
}

export async function getClanTowerStandings(eventId: string): Promise<ClanTowerStanding[]> {
  const conquests = await prisma.rpgClanTowerConquest.findMany({
    where: { eventId },
    select: { clanId: true, floor: true, userId: true, conqueredAt: true },
  });
  return rankClanTower(conquests);
}

// ─────────────────────────────────────────────────────────────
// Dashboard
// ─────────────────────────────────────────────────────────────

export async function getClanTowerDashboard(guildId: string) {
  const [settings, clans, open, last] = await Promise.all([
    getClanTowerConfig(guildId),
    clansEnabled(guildId),
    prisma.rpgClanTowerEvent.findFirst({ where: { guildId, status: 'OPEN' }, orderBy: { startsAt: 'desc' } }),
    prisma.rpgClanTowerEvent.findFirst({ where: { guildId, status: 'CLOSED' }, orderBy: { startsAt: 'desc' } }),
  ]);
  const names = new Map((await prisma.clan.findMany({ where: { guildId }, select: { id: true, name: true } })).map((clan) => [clan.id, clan.name]));
  const [standings, totals] = open
    ? await Promise.all([getClanTowerStandings(open.id), getClanTowerTotals(open.id)])
    : [[], new Map<string, number>()];
  const timezone = await resolveGuildTimezone(guildId);
  const next = planNextRaidWindow(new Date(), { weekday: settings.weekday, hour: settings.hour, durationHours: settings.durationHours }, timezone);
  return {
    settings,
    clansEnabled: clans,
    current: open
      ? {
        startsAt: open.startsAt,
        endsAt: open.endsAt,
        standings: standings.map((standing) => ({
          clanId: standing.clanId,
          name: names.get(standing.clanId) ?? '',
          floors: standing.floors,
          rank: standing.rank,
          climbers: standing.climbers.slice(0, 3),
          totalFloors: totals.get(standing.clanId) ?? 0,
          milestones: clanTowerBonus(totals.get(standing.clanId) ?? 0, settings.milestones).reached,
        })),
      }
      : null,
    last: last ? { startsAt: last.startsAt, endsAt: last.endsAt, results: last.results } : null,
    nextOpensAt: open ? null : next.opensAt,
  };
}
