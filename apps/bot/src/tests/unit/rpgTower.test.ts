import { describe, expect, test } from 'bun:test';
import {
  TowerRng,
  normalizeTowerReward,
  normalizeTowerSettings,
  normalizeTowerUpgrades,
  towerDailySeed,
  towerDayKey,
  towerDailyChallenge,
} from '../../services/features/rpg/rpgTowerPolicy.js';
import {
  defaultTowerLayout,
  floorLayout,
  normalizeTowerFloors,
  normalizeTowerLayout,
  shortestPathToExit,
  towerCardTags,
  towerFloorLabel,
  visibleRooms,
} from '../../services/features/rpg/rpgTowerMap.js';
import { renderTowerImage } from '../../services/features/rpg/rpgTowerRender.js';

describe('étages', () => {

  test('le générateur est reproductible', () => {
    const a = new TowerRng(42);
    const b = new TowerRng(42);
    expect([a.next(), a.next(), a.next()]).toEqual([b.next(), b.next(), b.next()]);
  });
});

describe('réglages et récompenses', () => {
  test('les réglages sont bornés', () => {
    const result = normalizeTowerSettings({ floorGrowthPercent: 500, deathShardPercent: -3, entryMode: 'X' });
    expect(result.ok).toBe(true);
    if (!result.ok) return;
    expect(result.value.floorGrowthPercent).toBe(30);
    expect(result.value.deathShardPercent).toBe(0);
    expect(result.value.entryMode).toBe('COMPRESSED');
    expect(result.value.upgrades.map((upgrade) => upgrade.id)).toEqual(['potion', 'vigor']);
    expect(result.value.merchant.healPercent).toBe(40);
  });

  test('deux améliorations au même identifiant sont refusées', () => {
    expect(normalizeTowerUpgrades([
      { id: 'a', effect: 'GOLD', perLevel: 5, maxLevel: 1, baseCost: 1 },
      { id: 'a', effect: 'CRIT', perLevel: 5, maxLevel: 1, baseCost: 1 },
    ]).ok).toBe(false);
  });

  test('une récompense vide ou un titre répétable sont refusés', () => {
    expect(normalizeTowerReward({ kind: 'SHOP', name: 'Rien' }).ok).toBe(false);
    expect(normalizeTowerReward({ kind: 'SHOP', name: 'Titre', titleId: 't1', repeatable: true }).ok).toBe(false);
    expect(normalizeTowerReward({ kind: 'MILESTONE', name: 'Palier', floor: 20, shards: 50 }).ok).toBe(true);
  });

  test('un palier peut ne donner que des points de clan, de l\'XP ou un objet', () => {
    const clan = normalizeTowerReward({ kind: 'MILESTONE', name: 'Bannière', floor: 10, clanPoints: 25, titleId: 't1' });
    expect(clan.ok).toBe(true);
    if (clan.ok) {
      expect(clan.value.clanPoints).toBe(25);
      expect(clan.value.titleId).toBe('t1');
    }
    expect(normalizeTowerReward({ kind: 'MILESTONE', name: 'Savoir', floor: 5, xp: 100 }).ok).toBe(true);
    expect(normalizeTowerReward({ kind: 'SHOP', name: 'Coffre', price: 50, itemName: ' Potion ' }).ok).toBe(true);
    expect(normalizeTowerReward({ kind: 'MILESTONE', name: 'Rien', floor: 5, clanPoints: -4 }).ok).toBe(false);
  });

  test('un article peut monter une statistique du RPG, à quantité limitée', () => {
    const force = normalizeTowerReward({ kind: 'SHOP', name: 'Force', price: 50, stat: 'ATTACK', statAmount: 1, repeatable: true, maxPurchases: 10 });
    expect(force.ok).toBe(true);
    if (force.ok) {
      expect(force.value).toMatchObject({ stat: 'ATTACK', statAmount: 1, maxPurchases: 10 });
    }
    // Une stat seule suffit à faire une récompense, et sa quantité est bornée.
    const points = normalizeTowerReward({ kind: 'SHOP', name: 'Points', price: 50, stat: 'POINTS', statAmount: 999 });
    expect(points.ok && points.value.statAmount).toBe(100);
    expect(normalizeTowerReward({ kind: 'SHOP', name: 'Faux', price: 50, stat: 'LUCK' }).ok).toBe(false);
    // La limite n'a de sens que sur un article répétable : un article unique s'achète une fois.
    const single = normalizeTowerReward({ kind: 'SHOP', name: 'Unique', price: 50, stat: 'SPEED', maxPurchases: 5 });
    expect(single.ok && single.value.maxPurchases).toBe(0);
    const milestone = normalizeTowerReward({ kind: 'MILESTONE', name: 'Palier', floor: 10, stat: 'RANDOM', statAmount: 2 });
    expect(milestone.ok && milestone.value.maxPurchases).toBe(0);
  });

  test('un article peut n\'offrir que de l\'énergie max, bornée au plafond', () => {
    const energy = normalizeTowerReward({ kind: 'SHOP', name: 'Endurance', price: 80, maxEnergy: 50, repeatable: true });
    expect(energy.ok && energy.value.maxEnergy).toBe(50);
    const huge = normalizeTowerReward({ kind: 'SHOP', name: 'Démesure', price: 80, maxEnergy: 9_000_000 });
    expect(huge.ok && huge.value.maxEnergy).toBe(2_000_000);
    expect(normalizeTowerReward({ kind: 'SHOP', name: 'Rien', price: 80, maxEnergy: 0 }).ok).toBe(false);
  });

  test('un article peut n\'offrir que des bons de reconversion, bornés', () => {
    const voucher = normalizeTowerReward({ kind: 'SHOP', name: 'Bon de reconversion', price: 300, reclassVouchers: 1, repeatable: true });
    expect(voucher.ok && voucher.value.reclassVouchers).toBe(1);
    const many = normalizeTowerReward({ kind: 'SHOP', name: 'Liasse', price: 300, reclassVouchers: 50 });
    expect(many.ok && many.value.reclassVouchers).toBe(10);
    expect(normalizeTowerReward({ kind: 'SHOP', name: 'Rien', price: 300, reclassVouchers: 0 }).ok).toBe(false);
  });

  test('la remise à zéro ne se règle que sur une limite', () => {
    const daily = normalizeTowerReward({ kind: 'SHOP', name: 'Force', price: 50, stat: 'ATTACK', repeatable: true, maxPurchases: 3, limitPeriod: 'DAILY' });
    expect(daily.ok && daily.value.limitPeriod).toBe('DAILY');
    const unlimited = normalizeTowerReward({ kind: 'SHOP', name: 'Force', price: 50, stat: 'ATTACK', repeatable: true, maxPurchases: 0, limitPeriod: 'DAILY' });
    expect(unlimited.ok && unlimited.value.limitPeriod).toBe('NEVER');
    const bogus = normalizeTowerReward({ kind: 'SHOP', name: 'Force', price: 50, stat: 'ATTACK', repeatable: true, maxPurchases: 3, limitPeriod: 'HOURLY' });
    expect(bogus.ok && bogus.value.limitPeriod).toBe('NEVER');
  });
});

describe('carte de la Tour', () => {
  const room = (x: number, y: number, type: string, extra: Record<string, unknown> = {}) => ({ x, y, type, ...extra });
  const SMALL = {
    width: 4,
    height: 4,
    rooms: [room(0, 0, 'START'), room(1, 0, 'CHEST', { chest: 'GOLD' }), room(2, 0, 'BOSS')],
  };

  test('la carte d\'exemple est valide', () => {
    const result = normalizeTowerLayout(defaultTowerLayout());
    expect(result.ok).toBe(true);
    if (result.ok) expect(shortestPathToExit(result.value)).toBe(5);
  });

  test('une carte sans boss, avec deux départs ou une salle isolée est refusée', () => {
    expect(normalizeTowerLayout({ width: 4, height: 4, rooms: [room(0, 0, 'START'), room(1, 0, 'MONSTER')] }).ok).toBe(false);
    expect(normalizeTowerLayout({ ...SMALL, rooms: [...SMALL.rooms, room(0, 3, 'START')] }).ok).toBe(false);
    expect(normalizeTowerLayout({ ...SMALL, rooms: [...SMALL.rooms, room(0, 3, 'MONSTER')] }).ok).toBe(false);
  });

  test('un étage a exactement un gardien, celui qui le ferme', () => {
    expect(normalizeTowerLayout({ ...SMALL, rooms: [...SMALL.rooms, room(0, 2, 'BOSS'), room(0, 1, 'EMPTY')] }).ok).toBe(false);
  });

  test('le boss occupe 2×2 : il ne peut ni déborder ni chevaucher', () => {
    expect(normalizeTowerLayout({ ...SMALL, rooms: [room(0, 0, 'START'), room(3, 0, 'BOSS')] }).ok).toBe(false);
    expect(normalizeTowerLayout({ ...SMALL, rooms: [...SMALL.rooms, room(3, 1, 'MONSTER')] }).ok).toBe(false);
  });

  test('après le dernier étage dessiné, la montée reprend au premier', () => {
    const a = { ...defaultTowerLayout(), name: 'A' };
    const b = { ...defaultTowerLayout(), name: 'B' };
    expect(floorLayout([a, b], 1)?.name).toBe('A');
    expect(floorLayout([a, b], 2)?.name).toBe('B');
    expect(floorLayout([a, b], 3)?.name).toBe('A');
    expect(floorLayout([], 3)).toBeNull();
  });

  test('chaque carte porte son étage et sa lettre de variante', () => {
    const floors = [
      defaultTowerLayout(),
      { ...defaultTowerLayout(), variant: true },
      defaultTowerLayout(),
      defaultTowerLayout(),
      { ...defaultTowerLayout(), variant: true },
      { ...defaultTowerLayout(), variant: true },
    ];
    const labels = towerCardTags(floors).map((tag) => towerFloorLabel(tag.floor, tag.variant));
    expect(labels).toEqual(['1-A', '1-B', '2', '3-A', '3-B', '3-C']);
  });

  test('le poids d\'une variante règle sa chance d\'être tirée', () => {
    const floors = [{ ...defaultTowerLayout(), name: 'A', weight: 9 }, { ...defaultTowerLayout(), name: 'B', variant: true, weight: 1 }];
    expect(towerCardTags(floors).map((tag) => tag.chance)).toEqual([90, 10]);
    let rare = 0;
    for (let seed = 0; seed < 2000; seed++) if (floorLayout(floors, 1, seed)!.name === 'B') rare += 1;
    expect(rare).toBeGreaterThan(120);
    expect(rare).toBeLessThan(280);
    // Sans poids enregistré, les variantes sont à parts égales.
    expect(towerCardTags([defaultTowerLayout(), { ...defaultTowerLayout(), variant: true }]).map((tag) => tag.chance)).toEqual([50, 50]);
  });

  test('la première carte ne peut pas être une variante', () => {
    const result = normalizeTowerFloors([{ ...defaultTowerLayout(), variant: true }, { ...defaultTowerLayout(), variant: true }]);
    expect(result.ok).toBe(true);
    if (!result.ok) return;
    expect(result.value.map((layout) => layout.variant)).toEqual([false, true]);
  });

  test('un étage invalide est signalé par son numéro', () => {
    const result = normalizeTowerFloors([defaultTowerLayout(), { width: 4, height: 4, rooms: [room(0, 0, 'START')] }]);
    expect(result.ok).toBe(false);
    if (!result.ok) expect(result.error.startsWith('Étage 2')).toBe(true);
  });
});

describe('rendu de la tour', () => {
  const isPng = (buffer: Buffer | null) => buffer !== null && buffer.subarray(0, 8).equals(Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]));

  test('l\'étage en cours se dessine dans la tour, avec son échelle', async () => {
    const layout = { ...defaultTowerLayout(), name: 'Caserne' };
    const image = await renderTowerImage({
      kind: 'map',
      title: 'Étage 3 · Caserne',
      layout,
      pos: '3-8',
      cleared: ['3-8', '3-7'],
      targets: ['3-6'],
      ladder: [
        { label: 'Étage 5', status: 'next' },
        { label: 'Étage 4', status: 'next' },
        { label: 'Étage 3 · Caserne', status: 'current' },
        { label: 'Étage 2', status: 'done' },
        { label: 'Étage 1', status: 'done' },
      ],
    });
    expect(isPng(image)).toBe(true);
  });

  test('en portes aléatoires, la tour se voit de face, même au premier étage', async () => {
    for (const floor of [1, 10, 250]) {
      const image = await renderTowerImage({ kind: 'shaft', title: 'La Tour', floor, bossEvery: 10, floorLabel: (value) => `Étage ${value}` });
      expect(isPng(image)).toBe(true);
    }
  });
});

describe('profondeur de la Tour', () => {

  describe('défi du jour', () => {
    test('la contrainte du jour est la même pour tout le serveur, et change d\'un jour à l\'autre', () => {
      const today = towerDailyChallenge('guild-1', '2026-09-29');
      expect(towerDailyChallenge('guild-1', '2026-09-29')).toEqual(today);
      expect(today.modifier).not.toBe('NONE');
      const week = new Set(['2026-09-23', '2026-09-24', '2026-09-25', '2026-09-26', '2026-09-27', '2026-09-28', '2026-09-29']
        .map((day) => JSON.stringify(towerDailyChallenge('guild-1', day))));
      expect(week.size).toBeGreaterThan(1);
    });
  });

  test('le brouillard ne montre que les salles faites, la sienne et leurs voisines', () => {
    const layout = { ...defaultTowerLayout(), fog: true };
    const visible = visibleRooms(layout, '3-8', ['3-8']);
    expect(visible && [...visible].sort()).toEqual(['3-7', '3-8']);
    expect(visibleRooms({ ...layout, fog: false }, '3-8', [])).toBeNull();
  });

  test('l\'ascension du jour a la même graine pour tout le serveur le même jour', () => {
    const day = towerDayKey(new Date('2026-09-28T15:00:00Z'));
    expect(day).toBe('2026-09-28');
    expect(towerDailySeed('123', day)).toBe(towerDailySeed('123', day));
    expect(towerDailySeed('123', day)).not.toBe(towerDailySeed('123', '2026-09-29'));
  });

  test('l\'ascension du jour change à minuit dans le fuseau du serveur', () => {
    const lateEvening = new Date('2026-09-28T23:30:00Z');
    expect(towerDayKey(lateEvening)).toBe('2026-09-28');
    expect(towerDayKey(lateEvening, 'Europe/Paris')).toBe('2026-09-29');
    // Un fuseau inconnu ne casse rien : on retombe sur UTC.
    expect(towerDayKey(lateEvening, 'Pas/Un_Fuseau')).toBe('2026-09-28');
  });
});

describe('sorties d\'étage', () => {
  const room = (x: number, y: number, type: string, extra: Record<string, unknown> = {}) => ({ x, y, type, ...extra });

  test('une carte refuse deux sorties, une clé sans escalier ou un sceau sans portail', () => {
    expect(normalizeTowerLayout({ width: 4, height: 4, rooms: [room(0, 0, 'START'), room(2, 0, 'BOSS'), room(0, 1, 'STAIRS'), room(1, 1, 'ELITE', { key: true })] }).ok).toBe(false);
    expect(normalizeTowerLayout({ width: 4, height: 4, rooms: [room(0, 0, 'START'), room(2, 0, 'BOSS'), room(0, 1, 'ELITE', { key: true })] }).ok).toBe(false);
    expect(normalizeTowerLayout({ width: 4, height: 4, rooms: [room(0, 0, 'START'), room(2, 0, 'BOSS'), room(0, 1, 'SEAL')] }).ok).toBe(false);
    // L'épreuve n'est plus une sortie : seule, elle ne ferme pas l'étage ; elle peut garder une clé.
    expect(normalizeTowerLayout({ width: 4, height: 4, rooms: [room(0, 0, 'START'), room(1, 0, 'TRIAL')] }).ok).toBe(false);
    expect(normalizeTowerLayout({ width: 4, height: 4, rooms: [room(0, 0, 'START'), room(1, 0, 'TRIAL', { key: true }), room(0, 1, 'STAIRS')] }).ok).toBe(true);
    expect(normalizeTowerLayout({ width: 4, height: 4, rooms: [room(0, 0, 'START'), room(1, 0, 'STAIRS')] }).ok).toBe(false);
    expect(normalizeTowerLayout({ width: 4, height: 4, rooms: [room(0, 0, 'START'), room(1, 0, 'GATE')] }).ok).toBe(false);
  });
});

describe('mimiques, mercenaires, pièges et ambiances', () => {
  const room = (x: number, y: number, type: string) => ({ x, y, type });

  test('une ambiance inconnue retombe sur aucune', () => {
    const flooded = normalizeTowerLayout({ width: 4, height: 4, modifier: 'FLOODED', rooms: [room(0, 0, 'START'), room(1, 0, 'BOSS')] });
    const unknown = normalizeTowerLayout({ width: 4, height: 4, modifier: 'LAVA', rooms: [room(0, 0, 'START'), room(1, 0, 'BOSS')] });
    expect(flooded.ok && flooded.value.modifier).toBe('FLOODED');
    expect(unknown.ok && unknown.value.modifier).toBe('NONE');
  });
});

describe('achats, chaleur, mentor et combat automatique', () => {
  const room = (x: number, y: number, type: string, extra: Record<string, unknown> = {}) => ({ x, y, type, ...extra });

  test('une seule sorte d\'entrée par étage, en nombre permis', () => {
    const ok = (rooms: ReturnType<typeof room>[]) => normalizeTowerLayout({ width: 4, height: 4, rooms }).ok;
    expect(ok([room(0, 0, 'WELL'), room(1, 0, 'WELL'), room(2, 0, 'EXIT')])).toBe(true);
    expect(ok([room(0, 0, 'WELL'), room(1, 0, 'EXIT')])).toBe(false);
    expect(ok([room(0, 0, 'START'), room(1, 0, 'WELL'), room(2, 0, 'WELL'), room(3, 0, 'EXIT')])).toBe(false);
    expect(ok([room(0, 0, 'ENTRANCE'), room(1, 0, 'ENTRANCE'), room(2, 0, 'EXIT')])).toBe(true);
  });

});
