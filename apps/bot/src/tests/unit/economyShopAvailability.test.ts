import { describe, expect, test } from 'bun:test';
import {
  hasModuleReward,
  isShopItemUnlocked,
  normalizeRpgGuildLevel,
  rpgGuildXpNeeded,
} from '../../services/features/economyPolicy.js';

const ALL_MODULES = { levelingEnabled: true, clanPointsEnabled: true, raidEnabled: true };

describe('récompenses de modules en boutique', () => {
  test('un objet sans récompense de module reste vendable partout', () => {
    const plain = { levelXpReward: 0, clanPointsReward: 0 };
    expect(isShopItemUnlocked(plain, { levelingEnabled: false, clanPointsEnabled: false, raidEnabled: true })).toBe(true);
    expect(isShopItemUnlocked({}, { levelingEnabled: false, clanPointsEnabled: false, raidEnabled: true })).toBe(true);
  });

  test("l'XP ne se vend que si le module Niveaux tourne", () => {
    const scroll = { levelXpReward: 500, clanPointsReward: 0 };
    expect(isShopItemUnlocked(scroll, ALL_MODULES)).toBe(true);
    expect(isShopItemUnlocked(scroll, { levelingEnabled: false, clanPointsEnabled: true, raidEnabled: true })).toBe(false);
  });

  test('les points de clan ne se vendent que si le pont clans est ouvert', () => {
    const banner = { levelXpReward: 0, clanPointsReward: 50 };
    expect(isShopItemUnlocked(banner, ALL_MODULES)).toBe(true);
    expect(isShopItemUnlocked(banner, { levelingEnabled: true, clanPointsEnabled: false, raidEnabled: true })).toBe(false);
  });

  test('un objet mixte exige les deux modules', () => {
    const mixed = { levelXpReward: 100, clanPointsReward: 10 };
    expect(isShopItemUnlocked(mixed, { levelingEnabled: true, clanPointsEnabled: false, raidEnabled: true })).toBe(false);
    expect(isShopItemUnlocked(mixed, { levelingEnabled: false, clanPointsEnabled: true, raidEnabled: true })).toBe(false);
    expect(isShopItemUnlocked(mixed, ALL_MODULES)).toBe(true);
  });
});

describe('tirage du marché noir', () => {

  test('une récompense de module se reconnaît quel que soit le module', () => {
    expect(hasModuleReward({ levelXpReward: 0, clanPointsReward: 0 })).toBe(false);
    expect(hasModuleReward({ levelXpReward: 1, clanPointsReward: 0 })).toBe(true);
    expect(hasModuleReward({ levelXpReward: 0, clanPointsReward: 1 })).toBe(true);
    expect(hasModuleReward({})).toBe(false);
  });
});

describe('potion d’assaut de raid', () => {

  test('compte comme une récompense de module', () => {
    expect(hasModuleReward({ raidAssaultBonus: 2 })).toBe(true);
    expect(hasModuleReward({ raidAssaultBonus: 0 })).toBe(false);
  });
});

describe('progression d’une guilde RPG', () => {
  test('garde l’XP tant que le palier n’est pas atteint', () => {
    expect(normalizeRpgGuildLevel({ level: 1, xp: 999 })).toEqual({ level: 1, xp: 999 });
  });

  test('passe le palier et reporte l’excédent', () => {
    expect(normalizeRpgGuildLevel({ level: 1, xp: 1200 })).toEqual({ level: 2, xp: 200 });
  });

  // Un raid abattu verse d'un coup de quoi franchir plusieurs paliers : s'arrêter au
  // premier laisserait l'excédent dormir en base sans jamais servir.
  test('franchit plusieurs paliers d’un seul versement', () => {
    const next = normalizeRpgGuildLevel({ level: 1, xp: rpgGuildXpNeeded(1) + rpgGuildXpNeeded(2) + 50 });
    expect(next).toEqual({ level: 3, xp: 50 });
  });

  test('un état aberrant ne produit pas un niveau aberrant', () => {
    expect(normalizeRpgGuildLevel({ level: 0, xp: -10 })).toEqual({ level: 1, xp: 0 });
  });
});
