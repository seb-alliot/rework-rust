/**
 * Ce que l'AutoMod de Discord a déjà fait à un membre, noté dans Redis par le bot Rust
 * (`rework-rust/src/discord/safety/automod/discord_filters/marks.rs`) : même clé, mêmes champs.
 *
 * Si Discord a déjà averti ou mis en timeout le membre, un filtre de Kotbo ne sanctionne
 * que s'il va plus loin.
 */

import type { AutoSanction } from './autoSanction.js';
import { getRedis } from '../../infra/redis.js';
import { logger } from '../../utils/logger.js';

/** Lourdeur croissante : DELETE < WARN < TIMEOUT < KICK < SOFTBAN < JAIL < BAN. */
const SANCTION_ORDER: readonly AutoSanction[] = ['DELETE', 'WARN', 'TIMEOUT', 'KICK', 'SOFTBAN', 'JAIL', 'BAN'];

/** Sanction la plus lourde déjà posée par Discord pour ce membre, ou null. */
async function discordSanctionFor(guildId: string, userId: string): Promise<AutoSanction | null> {
  const redis = getRedis();
  if (!redis) return null;
  try {
    const fields = await redis.hgetall(`automod:discord-mark:${guildId}:${userId}`);
    return SANCTION_ORDER.filter((action) => fields[`did:${action}`]).at(-1) ?? null;
  } catch (err) {
    logger.warn('DiscordAutoMod', 'Passages partagés illisibles :', err);
    return null;
  }
}

/** La sanction du filtre doit-elle être appliquée ? Oui sans passage de Discord, ou si elle est plus lourde. */
export async function shouldApplyAfterDiscord(guildId: string, userId: string, action: AutoSanction): Promise<boolean> {
  const existing = await discordSanctionFor(guildId, userId);
  return existing === null || SANCTION_ORDER.indexOf(action) > SANCTION_ORDER.indexOf(existing);
}
