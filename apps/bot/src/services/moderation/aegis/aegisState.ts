/**
 * État de l'API AegisAI et de sa file. Une fois AutoMod repris par le bot Rust, c'est lui
 * qui note les messages : ses chiffres remplacent ceux de ce bot.
 */
import { logger } from '../../../utils/logger.js';
import { askRustBot } from '../../core/askRustBot.js';
import { getAegisClient, type AegisClientStatus } from './aegisClient.js';
import { getAegisQueueStats, type AegisQueueStats } from './aegisQueue.js';

const RUST_ANSWER_MS = 3000;

export type AegisState = { api: AegisClientStatus; queue: AegisQueueStats };

export async function getAegisState(guildId = ''): Promise<AegisState> {
  const asked = await askRustBot('automod', 'aegis_status', guildId, {}, RUST_ANSWER_MS);
  if (asked.state === 'answered') return asked.answer as AegisState;
  const own = { api: getAegisClient().status(), queue: await getAegisQueueStats() };
  if (asked.state === 'notTakenOver') return own;
  logger.warn('AegisAI', `État non rendu par le bot Rust : ${asked.reason}`);
  return { ...own, queue: { ...own.queue, backend: 'stopped' } };
}
