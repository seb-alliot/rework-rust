/**
 * Réglages du marché entre joueurs, partagés entre le bot, qui les applique, et le
 * dashboard, dont les champs doivent proposer exactement les bornes que le bot accepte.
 */

import { clampEconomyInt, type IntRange } from './rewards.js';

/** Prix total d'une annonce, lot compris. */
export const LISTING_PRICE_RANGE = { min: 1, max: 100_000_000 } as const;

export const MARKET_SETTING_RANGES = {
  /** Part du prix de vente retenue au vendeur, en %. */
  marketplaceTaxPercent: { min: 0, max: 50 },
  /** Durée maximale d'une annonce, en heures. */
  marketMaxDurationHours: { min: 1, max: 168 },
  /** Annonces ouvertes en même temps par membre ; 0 : sans limite. */
  marketMaxListings: { min: 0, max: 100 },
  // Prix par exemplaire : bornés sur le lot, un lot de dix contournerait la limite.
  marketMinUnitPrice: LISTING_PRICE_RANGE,
  marketMaxUnitPrice: LISTING_PRICE_RANGE,
  /** Surenchère minimale, en % de l'offre en cours. */
  marketBidStepPercent: { min: 0, max: 50 },
  /** Temps garanti après une offre de dernière minute ; 0 : aucune prolongation. */
  marketAntiSnipeMin: { min: 0, max: 60 },
  /** Prix de vente à partir duquel une vente est annoncée ; 0 : jamais. */
  marketBigSalePrice: { min: 0, max: LISTING_PRICE_RANGE.max },
} as const satisfies Record<string, IntRange>;

export type MarketSettingNumber = keyof typeof MARKET_SETTING_RANGES;

export const MARKET_SETTING_SWITCHES = ['marketLockBidAuctions', 'marketDmEnabled', 'marketAnnounceListings'] as const;
export type MarketSettingSwitch = (typeof MARKET_SETTING_SWITCHES)[number];

export type MarketSettings = Record<MarketSettingNumber, number> & Record<MarketSettingSwitch, boolean> & {
  marketBlockedItemIds: string[];
  marketAnnounceChannelId: string | null;
};

export const DEFAULT_MARKET_SETTINGS: Readonly<MarketSettings> = {
  marketplaceTaxPercent: 5,
  marketMaxDurationHours: 168,
  marketMaxListings: 0,
  marketMinUnitPrice: LISTING_PRICE_RANGE.min,
  marketMaxUnitPrice: LISTING_PRICE_RANGE.max,
  marketBidStepPercent: 5,
  marketAntiSnipeMin: 5,
  marketBigSalePrice: 0,
  marketLockBidAuctions: true,
  marketDmEnabled: true,
  marketAnnounceListings: true,
  marketBlockedItemIds: [],
  marketAnnounceChannelId: null,
};

const NUMBER_KEYS = Object.keys(MARKET_SETTING_RANGES) as MarketSettingNumber[];

type MarketSettingsSource = { [Key in keyof MarketSettings]?: MarketSettings[Key] | null };

/** Réglages effectifs, lus sur la configuration économique. Une valeur hors bornes y est ramenée. */
export function marketSettings(source: MarketSettingsSource | null | undefined): MarketSettings {
  const settings: MarketSettings = { ...DEFAULT_MARKET_SETTINGS };
  for (const key of NUMBER_KEYS) {
    const value = source?.[key];
    if (typeof value === 'number') settings[key] = clampEconomyInt(value, MARKET_SETTING_RANGES[key]);
  }
  for (const key of MARKET_SETTING_SWITCHES) {
    const value = source?.[key];
    if (typeof value === 'boolean') settings[key] = value;
  }
  settings.marketBlockedItemIds = [...(source?.marketBlockedItemIds ?? [])];
  settings.marketAnnounceChannelId = source?.marketAnnounceChannelId ?? null;
  return settings;
}
