/**
 * État de l'API AegisAI et de sa file : le bot Rust note les messages, ce sont ses chiffres.
 * Sans réponse de lui, sa file est donnée pour arrêtée.
 */
import { logger } from '../../../utils/logger.js';
import { askRustBot } from '../../core/askRustBot.js';
import { getAegisClient, type AegisClientStatus } from './aegisClient.js';

const RUST_ANSWER_MS = 3000;

export type AegisQueueStats = {
  backend: 'redis' | 'memory' | 'stopped';
  depth: number;
  active: number;
  concurrency: number;
  processed: number;
  failed: number;
  dropped: number;
};

export type AegisState = { api: AegisClientStatus; queue: AegisQueueStats };

const STOPPED: AegisQueueStats = { backend: 'stopped', depth: 0, active: 0, concurrency: 0, processed: 0, failed: 0, dropped: 0 };

export async function getAegisState(guildId = ''): Promise<AegisState> {
  const asked = await askRustBot('automod', 'aegis_status', guildId, {}, RUST_ANSWER_MS);
  if (asked.state === 'answered') return asked.answer as AegisState;
  logger.warn('AegisAI', `État non rendu par le bot Rust : ${asked.reason}`);
  return { api: getAegisClient().status(), queue: STOPPED };
}
