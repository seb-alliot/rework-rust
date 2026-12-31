import { describe, expect, test } from 'bun:test';
import {
  CLAN_TOWER_DEFAULTS,
  clanTowerBonus,
  clanTowerMilestonesValid,
  normalizeClanTowerSettings,
  rankClanTower,
} from '../../services/features/rpg/rpgClanTowerPolicy.js';

const HOUR = 60 * 60 * 1000;
const start = new Date('2026-10-03T16:00:00Z');

describe('réglages de la Tour de clan', () => {
  test('les valeurs hors bornes sont ramenées, les absentes gardent leur repli', () => {
    const settings = normalizeClanTowerSettings({ weekday: 9, hour: -3, durationHours: 500, pointsPerFloor: 'x', podiumPoints: [10], announceChannelId: 'pas-un-id' });
    expect(settings.weekday).toBe(6);
    expect(settings.hour).toBe(0);
    expect(settings.durationHours).toBe(96);
    expect(settings.pointsPerFloor).toBe(CLAN_TOWER_DEFAULTS.pointsPerFloor);
    expect(settings.podiumPoints).toEqual([10, 0, 0]);
    expect(settings.announceChannelId).toBeNull();
  });

  test('un nom vide reprend le nom par défaut', () => {
    expect(normalizeClanTowerSettings({ name: '   ' }).name).toBe(CLAN_TOWER_DEFAULTS.name);
  });
});

describe('paliers collectifs', () => {
  test('chaque palier franchi ajoute son bonus aux précédents', () => {
    expect(clanTowerBonus(0, [10, 25, 50])).toEqual({ reached: 0, potions: 0, healthPercent: 0, attackPercent: 0, next: 10 });
    expect(clanTowerBonus(27, [10, 25, 50])).toEqual({ reached: 2, potions: 1, healthPercent: 10, attackPercent: 0, next: 50 });
    expect(clanTowerBonus(80, [10, 25, 50])).toMatchObject({ reached: 3, attackPercent: 10, next: null });
  });

  test('des paliers qui ne croissent pas sont refusés en bloc', () => {
    expect(normalizeClanTowerSettings({ milestones: [30, 20, 50] }).milestones).toEqual(CLAN_TOWER_DEFAULTS.milestones);
    expect(normalizeClanTowerSettings({ milestones: [5, 15, 40] }).milestones).toEqual([5, 15, 40]);
    expect(clanTowerMilestonesValid([10, 10, 20])).toBe(false);
    expect(clanTowerMilestonesValid([10, 20])).toBe(false);
  });
});

describe('classement et points', () => {
  const at = (hours: number) => new Date(start.getTime() + hours * HOUR);
  const conquests = [
    { clanId: 'A', floor: 1, userId: 'a1', conqueredAt: at(1) },
    { clanId: 'A', floor: 2, userId: 'a1', conqueredAt: at(2) },
    { clanId: 'A', floor: 3, userId: 'a2', conqueredAt: at(5) },
    { clanId: 'B', floor: 1, userId: 'b1', conqueredAt: at(1) },
    { clanId: 'B', floor: 2, userId: 'b1', conqueredAt: at(1) },
    { clanId: 'B', floor: 3, userId: 'b2', conqueredAt: at(3) },
    { clanId: 'C', floor: 1, userId: 'c1', conqueredAt: at(4) },
  ];

  test('l\'étage le plus haut d\'abord, puis le premier arrivé', () => {
    const standings = rankClanTower(conquests);
    expect(standings.map((standing) => [standing.clanId, standing.floors, standing.rank])).toEqual([['B', 3, 1], ['A', 3, 2], ['C', 1, 3]]);
    expect(standings[1].climbers).toEqual([{ userId: 'a1', floors: 2 }, { userId: 'a2', floors: 1 }]);
  });

  test('aucune conquête, aucun classement', () => {
    expect(rankClanTower([])).toEqual([]);
  });
});
