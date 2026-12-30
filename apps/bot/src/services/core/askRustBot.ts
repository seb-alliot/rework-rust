/**
 * Demandes au bot Rust, pour ce que lui seul garde en mémoire : les vocaux
 * temporaires, une fois `auto_thread` repris. Même liste Redis et même format que
 * `rework-rust/src/base/redis/asked_of_bot.rs` (`AskedOfBot`).
 */
import { randomUUID } from 'node:crypto';
import { getRedis } from '../../infra/redis.js';
import { getCurrentInstance } from '../../utils/instanceContext.js';
import { logger } from '../../utils/logger.js';

/** Ce qui reste dans Redis après ce délai n'intéresse plus personne. */
const KEPT_SECONDS = 60;
const BETWEEN_LOOKS_MS = 100;

type RedisClient = NonNullable<ReturnType<typeof getRedis>>;

export type RustAnswer =
  /** Le module est encore à ce bot, ou Redis ne répond pas : rien n'a été demandé. */
  | { state: 'notTakenOver' }
  | { state: 'answered'; answer: unknown }
  /** 503 : rien n'a été fait. 504 : le bot l'a prise et peut encore la faire. 500 : il a échoué. */
  | { state: 'unanswered'; status: 500 | 503 | 504; reason: string };

const waitingList = () => `discord-asked:${getCurrentInstance().discordClientId}`;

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
  const results = await redis.multi().lpush(waitingList(), written).expire(waitingList(), KEPT_SECONDS).exec();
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
    const application = getCurrentInstance().discordClientId;
    if (!application) return { state: 'notTakenOver' };
    // Partage illisible : tout est à ce bot, comme dans `rustOwnership.ts`.
    const taken = await redis.sismember(`discord-owner:${application}`, module).catch(() => 0);
    if (!taken) return { state: 'notTakenOver' };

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
