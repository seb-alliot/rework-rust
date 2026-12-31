/**
 * Demandes au bot Rust, pour ce que lui seul garde en mémoire : les vocaux
 * temporaires, une fois `auto_thread` repris. Même liste Redis et même format que
 * `rework-rust/src/base/redis/asked_of_bot.rs` (`AskedOfBot`).
 */
import { randomUUID } from 'node:crypto';
import { getRedis } from '../../infra/redis.js';
import { getCurrentInstance } from '../../utils/instanceContext.js';
import { logger } from '../../utils/logger.js';

/** Passé ce délai, le bot Rust ne fait plus ce qu'on lui a dit sans attendre de réponse. */
const KEPT_SECONDS = 60;
/** Un événement des automatisations attend, lui, un redémarrage entier du bot Rust. */
const EVENT_KEPT_SECONDS = 600;
/**
 * Chaque dépôt repousse la fin de toute la liste : autant que la demande qui attend le plus
 * longtemps, des deux côtés (`LIST_KEPT_SECONDS` dans `asked_of_bot.rs`).
 */
const LIST_KEPT_SECONDS = EVENT_KEPT_SECONDS;
const BETWEEN_LOOKS_MS = 100;

type RedisClient = NonNullable<ReturnType<typeof getRedis>>;

export type RustAnswer =
  /** Le module est encore à ce bot, ou Redis ne répond pas : rien n'a été demandé. */
  | { state: 'notTakenOver' }
  | { state: 'answered'; answer: unknown }
  /** 503 : rien n'a été fait. 504 : le bot l'a prise et peut encore la faire. 500 : il a échoué. */
  | { state: 'unanswered'; status: 500 | 503 | 504; reason: string };

const waitingList = () => `discord-asked:${getCurrentInstance().discordClientId}`;

/** Le module est-il au bot Rust, là, maintenant ? Partage illisible : tout est à ce bot, comme dans `rustOwnership.ts`. */
async function isTakenOver(redis: RedisClient, module: string): Promise<boolean> {
  const application = getCurrentInstance().discordClientId;
  if (!application) return false;
  return (await redis.sismember(`discord-owner:${application}`, module).catch(() => 0)) > 0;
}

/** Dépose la demande ; rend son identifiant et le texte déposé. */
async function deposit(
  redis: RedisClient,
  module: string,
  name: string,
  guildId: string,
  body: Record<string, unknown>,
  waitMs: number,
): Promise<{ id: string; written: string }> {
  const id = randomUUID();
  const written = JSON.stringify({ id, module, name, guild_id: guildId, body, until: Date.now() + waitMs });
  const results = await redis.multi().lpush(waitingList(), written).expire(waitingList(), LIST_KEPT_SECONDS).exec();
  const failure = results?.find(([error]) => error)?.[0];
  if (!results || failure) throw failure ?? new Error('demande non déposée');
  return { id, written };
}

/** Demande sans attendre de réponse. Ne lève jamais ; un échec est journalisé. */
export function tellRustBot(module: string, name: string, guildId: string, body: Record<string, unknown> = {}): void {
  const redis = getRedis();
  if (!redis) return;
  void deposit(redis, module, name, guildId, body, KEPT_SECONDS * 1000)
    .catch((err: unknown) => logger.warn('RustBot', `Demande « ${name} » non déposée pour ${guildId} :`, err));
}

/**
 * Confie un événement au module s'il est au bot Rust ; `false` quand il reste à ce bot, qui
 * doit alors s'en charger. Le partage est relu à chaque fois : un seul des deux agit, même
 * pendant une bascule. Ne lève jamais.
 */
export async function tellRustBotEvent(
  module: string,
  name: string,
  guildId: string,
  body: Record<string, unknown>,
): Promise<boolean> {
  const redis = getRedis();
  if (!redis) return false;
  try {
    if (!(await isTakenOver(redis, module))) return false;
    await deposit(redis, module, name, guildId, body, EVENT_KEPT_SECONDS * 1000);
    return true;
  } catch (err) {
    logger.warn('RustBot', `Événement « ${name} » non déposé pour ${guildId}, gardé par ce bot :`, err);
    return false;
  }
}

/** Demande et attend la réponse, `waitMs` au plus. Ne lève jamais. */
export async function askRustBot(
  module: string,
  name: string,
  guildId: string,
  body: Record<string, unknown>,
  waitMs: number,
): Promise<RustAnswer> {
  const redis = getRedis();
  if (!redis) return { state: 'notTakenOver' };
  try {
    if (!(await isTakenOver(redis, module))) return { state: 'notTakenOver' };

    const { id, written } = await deposit(redis, module, name, guildId, body, waitMs);
    const until = Date.now() + waitMs;
    while (Date.now() < until) {
      const answer = await redis.getdel(`discord-answer:${id}`);
      if (answer) {
        // Un `Result` de Rust : `{ "Ok": … }` ou `{ "Err": "raison" }`.
        const read = JSON.parse(answer) as { Ok?: unknown; Err?: string };
        return 'Ok' in read
          ? { state: 'answered', answer: read.Ok }
          : { state: 'unanswered', status: 500, reason: read.Err ?? 'réponse illisible' };
      }
      await new Promise((resolve) => setTimeout(resolve, BETWEEN_LOOKS_MS));
    }
    const left = await redis.lrem(waitingList(), 1, written);
    return left > 0
      ? { state: 'unanswered', status: 503, reason: 'le bot Rust ne tourne pas' }
      : { state: 'unanswered', status: 504, reason: 'le bot Rust est trop lent' };
  } catch (err) {
    return { state: 'unanswered', status: 503, reason: err instanceof Error ? err.message : String(err) };
  }
}
