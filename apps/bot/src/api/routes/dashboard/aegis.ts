import { Hono } from 'hono';
import type { Client } from 'discord.js';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';
import { type DashboardAccess } from '../../shared.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';
import { getAegisClient, AegisRequestError, AegisUnavailableError } from '../../../services/moderation/aegis/aegisClient.js';
import { getAegisQueueStats } from '../../../services/moderation/aegis/aegisQueue.js';
import { prepareText } from '../../../services/moderation/aegis/aegisText.js';
import { classifyTopics, scanText } from '../../../services/moderation/aegis/aegisProcessor.js';
import { decideToxicity } from '../../../services/moderation/aegis/aegisSignals.js';

const LOG = 'AegisAPI';

/** Valeurs par défaut du schéma, renvoyées tant que le serveur n'a rien enregistré. */
function defaultConfig(guildId: string) {
  return {
    guildId,
    enabled: false,
    trainingConsent: null,
    trainingConsentById: null,
    trainingConsentAt: null,
    analyzedUntil: null,
    historySync: null,
    reviewThreshold: 80,
    autoThreshold: 95,
    autoAction: 'DELETE_AND_WARN',
    warnWeight: 2,
    timeoutMinutes: 10,
    notifyMember: true,
    reviewChannelId: null,
    exemptChannelIds: [] as string[],
    exemptRoleIds: [] as string[],
    analyzeMessages: true,
    analyzeThreads: true,
    analyzeVoiceChats: true,
    analyzeExempt: true,
    analyzeEdits: true,
    analyzeNicknames: false,
    analyzeTickets: true,
    ticketPriorityBoost: false,
    analyzeToxicity: true,
    analyzeEmotions: true,
    analyzeTopics: true,
    conflictEnabled: false,
    conflictWindowSec: 120,
    conflictMessageThreshold: 4,
    conflictSlowmodeSec: 10,
    conflictDurationMin: 10,
    harassmentEnabled: false,
    harassmentWindowMin: 30,
    harassmentThreshold: 3,
    harassmentAction: 'ALERT',
    harassmentLongDays: 30,
    harassmentLongThreshold: 5,
    distressEnabled: false,
    distressThreshold: 95,
    distressChannelId: null,
    distressCooldownHours: 24,
  };
}

function canReview(access: DashboardAccess): boolean {
  return access.level === 'admin' || access.level === 'moderator';
}

/**
 * Kotbo × AegisAI.
 *
 *   GET    /aegis                              réglages, état de l'API et de la file
 *   POST   /aegis/test                         noter une phrase (partagée si le serveur l'a accepté)
 */
export function createAegisRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  router.onError((err, c) => {
    if (err instanceof AegisUnavailableError || err instanceof AegisRequestError) {
      // Le détail (clé absente, route en échec) concerne l'hébergeur, pas
      // l'administrateur du serveur : il reste dans les journaux.
      logger.warn(LOG, `AegisAI indisponible sur ${c.req.method} ${c.req.path} : ${err.message}`);
      return send(c, {
        error: err instanceof AegisUnavailableError && err.reason === 'not_configured'
          ? "AegisAI n'est pas configuré sur cette instance de Kotbo."
          : "AegisAI ne répond pas pour l'instant. Réessayez dans quelques instants.",
      }, 503);
    }
    logger.error(LOG, `Erreur sur ${c.req.method} ${c.req.path} :`, err);
    return fail(c, err, 'Erreur sur Kotbo × AegisAI', LOG);
  });

  router.get(`${base}/aegis`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const access = c.var.effectiveAccess;
    const [config, pendingCount, queue] = await Promise.all([
      prisma.aegisConfig.findUnique({ where: { guildId } }),
      prisma.aegisDetection.count({ where: { guildId, status: 'PENDING' } }),
      getAegisQueueStats(),
    ]);
    return send(c, {
      config: config ?? defaultConfig(guildId),
      saved: Boolean(config),
      pendingCount,
      status: { api: getAegisClient().status(), queue },
      canEdit: access.canManageSettings,
      canReview: canReview(access),
    });
  });

  router.post(`${base}/aegis/test`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const access = c.var.effectiveAccess;
    if (!canReview(access)) {
      return send(c, { error: 'Essai réservé au staff de modération.' }, 403);
    }
    const body = await readBody<{ text?: unknown }>(c);
    const raw = typeof body?.text === 'string' ? body.text.slice(0, 2000) : '';
    const text = prepareText(raw);
    if (!text) {
      return send(c, { error: 'Rien à analyser : écris au moins un mot.' }, 400);
    }
    const api = getAegisClient();
    if (!api.configured) {
      return send(c, { error: "AegisAI n'est pas configuré sur ce bot." }, 503);
    }
    const config = (await prisma.aegisConfig.findUnique({ where: { guildId } })) ?? defaultConfig(guildId);
    // Même règle que les messages : partagé pour l'entraînement seulement si
    // le serveur l'a accepté (Vie privée).
    const save = config.trainingConsent === true;
    const [scan, topics] = await Promise.all([scanText(text, save, config.autoThreshold, { toxicity: true, emotion: true }), classifyTopics(text)]);
    return send(c, {
      text,
      toxicity: scan.toxicity,
      emotion: scan.emotion,
      topics,
      decision: decideToxicity(scan.toxicity!, config, false),
      saved: save,
    });
  });

  return router;
}

