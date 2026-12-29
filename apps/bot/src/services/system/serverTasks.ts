/**
 * Tâches longues d'un serveur, qu'elles partent d'une commande (ici) ou du site
 * (serveur Rust, `server_tasks.rs`) : les deux processus se voient par la clé
 * Redis `server-task:<famille>:<serveur>`. Sans Redis, chacun ne connaît que
 * les siennes.
 */
import { getRedis } from '../../infra/redis.js';
import { logger } from '../../utils/logger.js';

export type ServerTask = { type: string; processed: number; total: number };

/** Sans nouvelles depuis ce délai, une tâche est finie : son processus s'est arrêté. */
const SECONDS_KEPT = 5 * 60;

const keyOf = (family: string, guildId: string) => `server-task:${family}:${guildId}`;

async function onRedis<T>(what: string, ask: (redis: NonNullable<ReturnType<typeof getRedis>>) => Promise<T>): Promise<T | null> {
  try {
    const redis = getRedis();
    return redis ? await ask(redis) : null;
  } catch (err) {
    logger.warn('ServerTasks', `${what} impossible dans Redis :`, err);
    return null;
  }
}

/** Dit à l'autre processus où en est la tâche ; à redire avant `SECONDS_KEPT`. */
export async function showServerTask(family: string, guildId: string, task: ServerTask): Promise<void> {
  await onRedis('Suivi de la tâche', (redis) => redis.setex(keyOf(family, guildId), SECONDS_KEPT, JSON.stringify(task)));
}

export async function forgetServerTask(family: string, guildId: string): Promise<void> {
  await onRedis('Fin de la tâche', (redis) => redis.del(keyOf(family, guildId)));
}

/** La tâche en cours dans l'autre processus, s'il y en a une. */
export async function serverTaskElsewhere(family: string, guildId: string): Promise<ServerTask | null> {
  const kept = await onRedis('Lecture des tâches', (redis) => redis.get(keyOf(family, guildId)));
  if (!kept) return null;
  try {
    const task = JSON.parse(kept) as Partial<ServerTask> | null;
    return task && typeof task.type === 'string'
      ? { type: task.type, processed: Number(task.processed) || 0, total: Number(task.total) || 0 }
      : null;
  } catch {
    return null;
  }
}
