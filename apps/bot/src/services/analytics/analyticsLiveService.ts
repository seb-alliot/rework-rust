/**
 * analyticsLiveService.ts
 *
 * Temps réel d'Analytics : les 30 dernières minutes de chaque serveur, comptées
 * en mémoire par le bot Rust, et diffusées d'ici.
 *
 * Diffusion : les pages Analytics ouvertes s'abonnent par WebSocket au sujet
 * `analytics-live:<guildId>` (droit de lecture vérifié à l'abonnement, cf.
 * dashboardApi.ts). Toutes les 5 secondes, chaque serveur suivi par au moins
 * un onglet reçoit un instantané, seulement s'il a changé.
 */

import { logger } from '../../utils/logger.js';
import { askRustBot } from '../core/askRustBot.js';

const PUBLISH_INTERVAL_MS = 5_000;
/** Au-delà, l'instantané suivant est déjà proche. */
const RUST_ANSWER_MS = 3_000;

interface LiveCount {
  channelId: string;
  name: string | null;
}

/** Même forme que `analytics_live` du bot Rust (`rework-rust/src/discord/analytics/live/`). */
export interface LiveSnapshot {
  type: 'analytics_live';
  guildId: string;
  at: string;
  since: string;
  windowMinutes: number;
  minutes: Array<{ at: string; messages: number; joins: number; leaves: number }>;
  messages: number;
  joins: number;
  leaves: number;
  authors: number;
  perMinute: number;
  channels: Array<LiveCount & { messages: number }>;
  voiceNow: number;
  voiceChannels: Array<LiveCount & { members: number }>;
  onlineNow: number;
}

/** Résumé d'un serveur : ce que montre la page publique. */
export interface LiveSummary {
  messages: number;
  authors: number;
  perMinute: number;
  channels: Array<[channelId: string, messages: number]>;
}

const subscribers = new Map<string, number>();
const lastPayload = new Map<string, string>();

export function addLiveSubscriber(guildId: string): void {
  subscribers.set(guildId, (subscribers.get(guildId) ?? 0) + 1);
}

export function removeLiveSubscriber(guildId: string): void {
  const n = (subscribers.get(guildId) ?? 1) - 1;
  if (n <= 0) {
    subscribers.delete(guildId);
    lastPayload.delete(guildId);
  } else {
    subscribers.set(guildId, n);
  }
}

export const liveTopic = (guildId: string) => `analytics-live:${guildId}`;

/** L'instantané du bot Rust, qui compte les messages du serveur ; `null` s'il ne répond pas. */
export async function readLiveSnapshot(guildId: string): Promise<LiveSnapshot | null> {
  const asked = await askRustBot('analytics', 'analytics_live', guildId, {}, RUST_ANSWER_MS);
  if (asked.state === 'answered') return asked.answer as LiveSnapshot;
  logger.warn('AnalyticsLive', `Instantané non rendu pour ${guildId} : ${asked.reason}`);
  return null;
}

/** Nul quand rien n'a été compté depuis 30 minutes, ou que le serveur ne collecte pas. */
export async function readLiveSummary(guildId: string): Promise<LiveSummary | null> {
  const asked = await readLiveSnapshot(guildId);
  if (!asked || asked.messages + asked.joins + asked.leaves === 0) return null;
  const { messages, authors, perMinute } = asked;
  return { messages, authors, perMinute, channels: asked.channels.map((c): [string, number] => [c.channelId, c.messages]) };
}

let timer: ReturnType<typeof setInterval> | null = null;
/** Serveurs dont l'instantané est en cours de lecture : un seul à la fois. */
const reading = new Set<string>();

async function publishLive(guildId: string, publish: (topic: string, payload: string) => void): Promise<void> {
  if (reading.has(guildId)) return;
  reading.add(guildId);
  try {
    const snapshot = await readLiveSnapshot(guildId);
    if (!snapshot || !subscribers.has(guildId)) return;
    // L'horodatage change à chaque tour : on compare sans lui.
    const { at: _at, ...comparable } = snapshot;
    const key = JSON.stringify(comparable);
    if (lastPayload.get(guildId) === key) return;
    lastPayload.set(guildId, key);
    publish(liveTopic(guildId), JSON.stringify(snapshot));
  } catch (err) {
    logger.warn('AnalyticsLive', `Instantané impossible pour ${guildId} :`, err);
  } finally {
    reading.delete(guildId);
  }
}

/** Lance la diffusion. `publish` est le `server.publish` du WebSocket du dashboard. */
export function startLivePublisher(publish: (topic: string, payload: string) => void): void {
  if (timer) return;
  timer = setInterval(() => {
    for (const guildId of subscribers.keys()) void publishLive(guildId, publish);
  }, PUBLISH_INTERVAL_MS);
  if (typeof timer.unref === 'function') timer.unref();
}
