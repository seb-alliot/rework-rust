/**
 * Renvoi de l'historique à AegisAI pour son entraînement
 * (`/api/admin/aegis/training*`). Réservé aux serveurs qui ont accepté le
 * partage. L'accès administrateur est vérifié en amont par `handleAdminRoutes`.
 */
import type { Client } from 'discord.js';
import type { Context } from 'hono';
import { fail, readBody, requestIp, send } from '../../hono/dashboard/kit.js';
import { type AuthClaims } from '../../shared.js';
import prisma from '../../../utils/db.js';
import { getAegisState } from '../../../services/moderation/aegis/aegisState.js';
import { askRustBot } from '../../../services/core/askRustBot.js';
import { UserFacingError } from '../../../utils/userFacingError.js';
import {
  isStale,
  readTrainingSync,
  type StartOutcome,
  type TrainingSyncState,
  type TrainingSyncStatus,
} from '../../../services/moderation/aegis/aegisTrainingSync.js';
import { collectGuildLabels } from '../../../services/analytics/adminInsightsService.js';
import { recordAdminAudit } from '../../../services/system/adminAuditService.js';

const reply = (c: Context, status: number, data: unknown) => send(c, data, status);
const SNOWFLAKE = /^\d{17,20}$/;

export type TrainingGuildRow = {
  guildId: string;
  name: string | null;
  consentAt: string | null;
  /** `INTERRUPTED` : en cours d'après la base, mais plus rien n'écrit. */
  status: TrainingSyncStatus | 'INTERRUPTED' | 'NEVER';
  startedAt: string | null;
  completedAt: string | null;
  error: string | null;
  channelsDone: number;
  channelsTotal: number;
  channelsSkipped: number;
  currentChannel: string | null;
  scanned: number;
  queued: number;
};

function rowOf(config: { guildId: string; trainingConsentAt: Date | null; trainingSync: unknown }, name: string | null): TrainingGuildRow {
  const state: TrainingSyncState | null = readTrainingSync(config.trainingSync);
  return {
    guildId: config.guildId,
    name,
    consentAt: config.trainingConsentAt?.toISOString() ?? null,
    status: !state ? 'NEVER' : isStale(state) ? 'INTERRUPTED' : state.status,
    startedAt: state?.startedAt ?? null,
    completedAt: state?.completedAt ?? null,
    error: state?.error ?? null,
    channelsDone: state?.channelsDone ?? 0,
    channelsTotal: state?.channelsTotal ?? 0,
    channelsSkipped: state?.channelsSkipped ?? 0,
    currentChannel: state?.current?.name ?? null,
    scanned: state?.scanned ?? 0,
    queued: state?.queued ?? 0,
  };
}

async function overview(client: Client) {
  const configs = await prisma.aegisConfig.findMany({
    where: { trainingConsent: true },
    select: { guildId: true, trainingConsentAt: true, trainingSync: true },
  });
  const labels = await collectGuildLabels(client, configs.map((config) => config.guildId));
  const guilds = configs
    .map((config) => rowOf(config, labels.get(config.guildId)?.name ?? null))
    .sort((a, b) => (a.name ?? a.guildId).localeCompare(b.name ?? b.guildId));
  const { api, queue } = await getAegisState();
  return {
    configured: api.configured,
    queue,
    guilds,
  };
}

const RUST_ANSWER_MS = 20_000;

/** Lance le renvoi : c'est le bot Rust qui relit l'historique, pour tous les serveurs qu'il voit. */
async function startSync(guildId: string | undefined): Promise<StartOutcome> {
  const asked = await askRustBot('automod', 'aegis_training_sync', guildId ?? '', guildId ? { guildId } : {}, RUST_ANSWER_MS);
  if (asked.state === 'unanswered') throw new Error(asked.reason);
  const answer = asked.answer as StartOutcome | { refused: string };
  if ('refused' in answer) throw new UserFacingError(answer.refused);
  return answer;
}

export async function handleAdminAegisTrainingRoutes(
  c: Context,
  parts: string[],
  client: Client,
  user: AuthClaims,
): Promise<Response | null> {
  if (parts[3] !== 'training') return null;
  const method = c.req.method;

  try {
    // GET /api/admin/aegis/training : serveurs qui ont accepté l'entraînement, et où en est leur renvoi.
    if (parts.length === 4 && method === 'GET') {
      return reply(c, 200, await overview(client));
    }

    // POST /api/admin/aegis/training/sync { guildId? } : sans guildId, tous les serveurs consentants.
    if (parts.length === 5 && parts[4] === 'sync' && method === 'POST') {
      const body = await readBody<{ guildId?: unknown }>(c);
      const guildId = typeof body?.guildId === 'string' ? body.guildId : undefined;
      if (body?.guildId !== undefined && (guildId === undefined || !SNOWFLAKE.test(guildId))) {
        return reply(c, 400, { error: 'Identifiant de serveur invalide.' });
      }
      if (guildId) {
        const consent = await prisma.aegisConfig.findUnique({ where: { guildId }, select: { trainingConsent: true } });
        if (consent?.trainingConsent !== true) {
          return reply(c, 409, { error: 'Ce serveur n’a pas accepté l’entraînement d’AegisAI.' });
        }
      }

      const outcome = await startSync(guildId);
      await recordAdminAudit({
        actorId: user.userId,
        actorName: user.username,
        action: 'aegis.training_sync',
        targetType: guildId ? 'guild' : 'global',
        targetId: guildId ?? 'all',
        summary: guildId
          ? `Renvoi de l'historique à AegisAI demandé (${outcome.started.length ? 'lancé' : 'déjà en cours'})`
          : `Renvoi de l'historique à AegisAI demandé pour ${outcome.started.length} serveur(s)`,
        metadata: { started: outcome.started, alreadyRunning: outcome.alreadyRunning },
        ip: requestIp(c),
      });
      return reply(c, 202, { ok: true, ...outcome });
    }
  } catch (error) {
    return fail(c, error, 'Impossible de gérer le renvoi pour l’entraînement. Réessaie.', 'AdminAegisTrainingAPI');
  }

  return null;
}
