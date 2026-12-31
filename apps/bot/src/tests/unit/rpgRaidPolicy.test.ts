import { describe, expect, test } from 'bun:test';
import {
  normalizeRaidBossInput,
  parseRaidSpells,
  planNextRaidWindow,
  splitRaidRewards,
  RAID_EQUAL_SHARE,
} from '../../services/features/rpg/rpgRaidPolicy.js';
import { RAID_SPELLS, } from '../../services/features/rpg/rpgRaidContent.js';

describe('fenêtre hebdomadaire', () => {
  test('vise le jour demandé, à l’heure demandée', () => {
    // Mercredi 26 août 2026, 10 h à Paris.
    const since = new Date('2026-08-26T08:00:00Z');
    const { opensAt, closesAt } = planNextRaidWindow(since, { weekday: 6, hour: 20, durationHours: 24 }, 'Europe/Paris');

    expect(opensAt.getUTCDay()).toBe(6);
    expect(opensAt.getTime()).toBeGreaterThan(since.getTime());
    expect(closesAt.getTime() - opensAt.getTime()).toBe(24 * 60 * 60 * 1000);
  });

  // Le jour même, une fois l'heure passée, le raid ne peut plus ouvrir « tout à l'heure ».
  test('le jour même après l’heure, la semaine suivante est visée', () => {
    const since = new Date('2026-08-29T20:00:00Z');
    const { opensAt } = planNextRaidWindow(since, { weekday: 6, hour: 20, durationHours: 24 }, 'Europe/Paris');

    expect(opensAt.getTime() - since.getTime()).toBeGreaterThan(6 * 24 * 60 * 60 * 1000);
  });

  test('l’heure reste celle du fuseau du serveur, été comme hiver', () => {
    const summer = planNextRaidWindow(new Date('2026-07-01T00:00:00Z'), { weekday: 6, hour: 20, durationHours: 2 }, 'Europe/Paris');
    const winter = planNextRaidWindow(new Date('2026-12-01T00:00:00Z'), { weekday: 6, hour: 20, durationHours: 2 }, 'Europe/Paris');

    // Paris est à UTC+2 en été et UTC+1 en hiver : 20 h locales ne tombent pas au même
    // instant UTC, ce qui est précisément ce que le fuseau doit faire.
    expect(summer.opensAt.getUTCHours()).toBe(18);
    expect(winter.opensAt.getUTCHours()).toBe(19);
  });
});

describe('partage des récompenses', () => {
  test('une part égale pour tous, le reste au prorata des dégâts', () => {
    const shares = splitRaidRewards([
      { userId: 'a', damage: 900 },
      { userId: 'b', damage: 100 },
    ], 1000);

    expect(shares.get('a')! + shares.get('b')!).toBeLessThanOrEqual(1000);
    expect(shares.get('a')!).toBeGreaterThan(shares.get('b')!);
    // Le petit contributeur garde au moins sa part égale : sans elle, les petits niveaux
    // ne reviendraient pas la semaine suivante.
    expect(shares.get('b')!).toBeGreaterThanOrEqual(Math.floor((1000 * RAID_EQUAL_SHARE) / 2));
  });

  test('cumule les assauts d’un même membre', () => {
    const shares = splitRaidRewards([
      { userId: 'a', damage: 300 },
      { userId: 'a', damage: 300 },
      { userId: 'b', damage: 600 },
    ], 600);

    expect(shares.get('a')).toBe(shares.get('b'));
  });

  test('une enveloppe vide ou sans participant ne verse rien', () => {
    expect(splitRaidRewards([], 500).size).toBe(0);
    expect(splitRaidRewards([{ userId: 'a', damage: 10 }], 0).size).toBe(0);
  });
});

describe('fiche de boss de raid', () => {
  const VALID = {
    name: 'Hydre Ancestrale',
    description: 'Chaque tête recousue rend la suivante plus affamée.',
    emoji: '🐍',
    level: 20,
    attack: 68,
    defense: 30,
    speed: 18,
    spellIds: ['devouring_maw', 'armor_breaker'],
  };

  test('résout les sorts depuis le catalogue', () => {
    const result = normalizeRaidBossInput(VALID);
    if (!result.ok) throw new Error(result.error);
    expect(result.value.spells.map((spell) => spell.id)).toEqual(['devouring_maw', 'armor_breaker']);
  });

  test('refuse un sort inconnu ou répété', () => {
    expect(normalizeRaidBossInput({ ...VALID, spellIds: ['nope'] }).ok).toBe(false);
    expect(normalizeRaidBossInput({ ...VALID, spellIds: ['frenzy', 'frenzy'] }).ok).toBe(false);
  });

  test('refuse un nom ou une description vides', () => {
    expect(normalizeRaidBossInput({ ...VALID, name: '  ' }).ok).toBe(false);
    expect(normalizeRaidBossInput({ ...VALID, description: '' }).ok).toBe(false);
  });

  test('ramène les statistiques aberrantes dans leurs bornes', () => {
    const result = normalizeRaidBossInput({ ...VALID, attack: 10_000_000, level: -5 });
    if (!result.ok) throw new Error(result.error);
    expect(result.value.attack).toBe(1_000_000);
    expect(result.value.level).toBe(1);
  });

  test('relit une colonne de sorts abîmée sans tomber', () => {
    expect(parseRaidSpells('pas du json')).toEqual([]);
    expect(parseRaidSpells([{ id: 'x' }])).toEqual([]);
    expect(parseRaidSpells(JSON.stringify(RAID_SPELLS)).length).toBe(RAID_SPELLS.length);
  });
});

describe('part égale réglée par le serveur', () => {
  const assaults = [{ userId: 'a', damage: 900 }, { userId: 'b', damage: 100 }];

  test('tout au prorata quand la part égale vaut zéro', () => {
    const shares = splitRaidRewards(assaults, 1000, 0);
    expect(shares.get('a')).toBe(900);
    expect(shares.get('b')).toBe(100);
  });

  test('tout à parts égales quand elle vaut 1', () => {
    const shares = splitRaidRewards(assaults, 1000, 1);
    expect(shares.get('a')).toBe(500);
    expect(shares.get('b')).toBe(500);
  });
});
