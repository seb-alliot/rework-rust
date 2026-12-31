import { describe, expect, test } from 'bun:test';
import {
  GUILD_PERK_CAPS,
  RPG_GUILD_BUILDINGS,
  aggregateGuildPerks,
  currentTier,
  getGuildBuilding,
  guildPerkCapsOf,
} from '../../services/features/rpg/rpgGuildBuildings.js';
import { DEFAULT_RPG_RULES } from '@kotbo/shared';

describe('catalogue du village de guilde', () => {
  test('les identifiants de bâtiments sont uniques', () => {
    // `buildingId` est la clé stockée en base : un doublon ferait pointer deux bâtiments
    // sur la même ligne de progression.
    const duplicates = RPG_GUILD_BUILDINGS
      .map((building) => building.id)
      .filter((id, index, all) => all.indexOf(id) !== index);

    expect(duplicates).toEqual([]);
  });

  test('chaque bâtiment a au moins un palier, et chacun un effet décrit', () => {
    for (const building of RPG_GUILD_BUILDINGS) {
      expect(building.tiers.length).toBeGreaterThan(0);
      for (const tier of building.tiers) {
        expect(tier.effect.length).toBeGreaterThan(0);
        // Un palier sans avantage coûterait du trésor sans rien changer au jeu.
        expect(Object.keys(tier.perks).length).toBeGreaterThan(0);
      }
    }
  });

  test('coûts et niveaux de guilde croissent de palier en palier', () => {
    for (const building of RPG_GUILD_BUILDINGS) {
      for (let i = 1; i < building.tiers.length; i++) {
        expect(building.tiers[i].cost).toBeGreaterThan(building.tiers[i - 1].cost);
        expect(building.tiers[i].guildLevel).toBeGreaterThanOrEqual(building.tiers[i - 1].guildLevel);
      }
    }
  });

  test('les paliers d un même bâtiment sont croissants sur chaque avantage', () => {
    // Les paliers se REMPLACENT : un palier supérieur moins généreux serait un
    // downgrade payant, exactement l'inverse de ce que le joueur achète.
    for (const building of RPG_GUILD_BUILDINGS) {
      for (let i = 1; i < building.tiers.length; i++) {
        const previous = building.tiers[i - 1].perks;
        const current = building.tiers[i].perks;
        for (const [key, value] of Object.entries(previous)) {
          expect(current[key as keyof typeof current] ?? 0).toBeGreaterThanOrEqual(value as number);
        }
      }
    }
  });

  test('aucun palier ne dépasse à lui seul le plafond de son avantage', () => {
    for (const building of RPG_GUILD_BUILDINGS) {
      for (const tier of building.tiers) {
        for (const [key, cap] of Object.entries(GUILD_PERK_CAPS)) {
          const value = tier.perks[key as keyof typeof tier.perks] ?? 0;
          expect(value).toBeLessThanOrEqual(cap);
        }
      }
    }
  });
});

describe('paliers', () => {

  test('un niveau stocké au-delà du catalogue retombe sur le dernier palier', () => {
    // Le catalogue peut avoir été réduit depuis la construction : la ligne survit en
    // base, mais elle ne doit pas lire hors du tableau.
    const market = getGuildBuilding('market')!;
    expect(currentTier(market, 99)).toBe(market.tiers[market.tiers.length - 1]);
  });
});

describe('aggregateGuildPerks', () => {
  test('un palier remplace le précédent au lieu de s y ajouter', () => {
    // Échoppe niveau 3 vaut −18 %, pas −5 % −10 % −18 %.
    const perks = aggregateGuildPerks([{ buildingId: 'market', level: 3 }]);
    expect(perks.shopDiscount).toBeCloseTo(0.18, 5);
  });

  test('des bâtiments différents se cumulent', () => {
    const perks = aggregateGuildPerks([
      { buildingId: 'barracks', level: 1 },
      { buildingId: 'vault', level: 1 },
    ]);

    expect(perks.attackFlat).toBe(3);
    expect(perks.defenseFlat).toBe(3);
    expect(perks.coinBonus).toBeCloseTo(0.06, 5);
  });

  test('ignore un bâtiment absent du catalogue', () => {
    const perks = aggregateGuildPerks([{ buildingId: 'batiment_supprime', level: 3 }]);
    expect(perks.shopDiscount).toBe(0);
  });

  test('un niveau zéro n accorde rien', () => {
    const perks = aggregateGuildPerks([{ buildingId: 'market', level: 0 }]);
    expect(perks.shopDiscount).toBe(0);
  });
});

describe('réglages du village par serveur', () => {
  test('les plafonds d origine sont ceux d avant les réglages', () => {
    expect(guildPerkCapsOf(DEFAULT_RPG_RULES)).toEqual(GUILD_PERK_CAPS);
  });

  test('un plafond abaissé borne les avantages cumulés', () => {
    const caps = guildPerkCapsOf({ ...DEFAULT_RPG_RULES, guildShopDiscountCapPct: 10, guildXpBonusCapPct: 80 });
    const perks = aggregateGuildPerks([{ buildingId: 'market', level: 3 }, { buildingId: 'tavern', level: 3 }], caps);
    expect(perks.shopDiscount).toBeCloseTo(0.1, 5);
    expect(perks.xpBonus).toBeCloseTo(0.22, 5);
  });
});
