import { Hono, type Context } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import {
  createSeason,
  updateSeason,
  startSeason,
  endSeason,
  parseSeasonInput,
  retrySeasonRewards,
  type SeasonInputError,
} from '../../../services/progression/seasonService.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';

/**
 * Refus de validation : un `code` que le dashboard traduit (`messageForApiCode`),
 * le texte français ne servant que de repli à un dashboard plus ancien.
 */
const INPUT_ERRORS: Record<SeasonInputError, { code: string; message: string }> = {
  BAD_NAME: { code: 'sea_bad_name', message: 'Le nom est requis et ne doit pas dépasser 80 caractères' },
  BAD_DATE: { code: 'sea_bad_date', message: 'Date invalide' },
  END_BEFORE_START: { code: 'sea_end_before_start', message: 'La fin doit venir après le début' },
  END_IN_PAST: { code: 'sea_end_in_past', message: 'La date de fin est déjà passée' },
  BAD_DURATION: { code: 'sea_bad_duration', message: 'Une saison dure entre 1 et 366 jours' },
  NOT_ARRAY: { code: 'sea_bad_reward_rank', message: 'Récompenses invalides' },
  TOO_MANY: { code: 'sea_too_many_rewards', message: 'Trop de récompenses' },
  BAD_RANK: { code: 'sea_bad_reward_rank', message: 'Rang de récompense invalide' },
  BAD_ROLE: { code: 'sea_bad_reward_role', message: 'Rôle de récompense invalide' },
  BAD_COINS: { code: 'sea_bad_reward_coins', message: 'Montant de pièces invalide' },
  EMPTY_REWARD: { code: 'sea_empty_reward', message: 'Chaque récompense donne un rôle, des pièces ou les deux' },
  DUPLICATE_RANK: { code: 'sea_duplicate_rank', message: 'Deux récompenses pour le même rang' },
  TIERS_NOT_ARRAY: { code: 'sea_bad_tier_xp', message: 'Paliers invalides' },
  TOO_MANY_TIERS: { code: 'sea_too_many_tiers', message: 'Trop de paliers' },
  BAD_TIER_XP: { code: 'sea_bad_tier_xp', message: 'Seuil de palier invalide' },
  BAD_TIER_ROLE: { code: 'sea_bad_reward_role', message: 'Rôle de palier invalide' },
  BAD_TIER_COINS: { code: 'sea_bad_reward_coins', message: 'Montant de pièces de palier invalide' },
  EMPTY_TIER: { code: 'sea_empty_reward', message: 'Chaque palier donne un rôle, des pièces ou les deux' },
  DUPLICATE_TIER: { code: 'sea_duplicate_tier', message: 'Deux paliers au même seuil' },
  BAD_TOP_ROLE: { code: 'sea_bad_top_role', message: 'Rôle du premier invalide' },
  BAD_ANNOUNCE_CHANNEL: { code: 'sea_bad_announce_channel', message: 'Salon d\'annonce invalide' },
};

function refuse(c: Context, status: number, code: string, message: string): Response {
  return send(c, { error: message, code }, status);
}

function refuseInput(c: Context, error: SeasonInputError): Response {
  return refuse(c, 400, INPUT_ERRORS[error].code, INPUT_ERRORS[error].message);
}

export function createSeasonsRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/seasons';

  const writeAccess = createMiddleware(async (c, next) => {
    if (c.req.method !== 'GET' && !c.var.effectiveAccess.canManageSettings) {
      return refuse(c, 403, 'sea_forbidden', 'Permissions insuffisantes');
    }
    await next();
  });
  const gate = [...guildRoute(client), writeAccess] as const;

  router.post(base, ...gate, async (c) => {
    try {
      const parsed = parseSeasonInput((await readBody(c)) ?? {});
      if ('error' in parsed) return refuseInput(c, parsed.error);
      return send(c, await createSeason(c.req.param('guildId'), parsed.input, client), 201);
    } catch (err) {
      logger.error('SeasonsAPI', 'Error creating season:', err);
      return fail(c, err, 'Erreur lors de la création', 'SeasonsAPI');
    }
  });

  router.patch(`${base}/:seasonId`, ...gate, async (c) => {
    try {
      const result = await updateSeason(c.req.param('guildId'), c.req.param('seasonId'), (await readBody(c)) ?? {}, client);
      if (result === 'updated') return send(c, { ok: true });
      if (result === 'not_found') return refuse(c, 404, 'sea_not_editable', 'Saison introuvable ou déjà terminée');
      return refuseInput(c, result);
    } catch (err) {
      logger.error('SeasonsAPI', 'Error updating season:', err);
      return fail(c, err, 'Erreur lors de la modification', 'SeasonsAPI');
    }
  });

  router.post(`${base}/:seasonId/start`, ...gate, async (c) => {
    try {
      const result = await startSeason(c.req.param('guildId'), c.req.param('seasonId'), client);
      if (result === 'started') return send(c, { ok: true });
      if (result === 'another_active') return refuse(c, 409, 'sea_another_active', 'Une saison est déjà en cours : termine-la avant d\'en ouvrir une autre');
      return refuse(c, 404, 'sea_not_startable', 'Saison introuvable ou déjà ouverte');
    } catch (err) {
      logger.error('SeasonsAPI', 'Error starting season:', err);
      return fail(c, err, 'Erreur lors du démarrage', 'SeasonsAPI');
    }
  });

  router.post(`${base}/:seasonId/end`, ...gate, async (c) => {
    try {
      const success = await endSeason(client, c.req.param('guildId'), c.req.param('seasonId'));
      if (success) return send(c, { ok: true });
      return refuse(c, 400, 'sea_end_failed', 'Impossible de terminer la saison');
    } catch (err) {
      logger.error('SeasonsAPI', 'Error ending season:', err);
      return fail(c, err, 'Erreur lors de la fin de saison', 'SeasonsAPI');
    }
  });

  router.post(`${base}/:seasonId/rewards/retry`, ...gate, async (c) => {
    try {
      const result = await retrySeasonRewards(client, c.req.param('guildId'), c.req.param('seasonId'));
      if (result === 'not_found') return refuse(c, 404, 'sea_rewards_not_found', 'Saison introuvable ou pas encore terminée');
      if (result === 'busy') return refuse(c, 409, 'sea_rewards_busy', 'Les récompenses de cette saison sont déjà en cours de reprise');
      return send(c, { ok: true, ...result });
    } catch (err) {
      logger.error('SeasonsAPI', 'Error retrying season rewards:', err);
      return fail(c, err, 'Erreur lors de la reprise des récompenses', 'SeasonsAPI');
    }
  });

  return router;
}
