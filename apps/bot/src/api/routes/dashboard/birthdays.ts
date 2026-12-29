/**
 * Routes dashboard du module Anniversaires.
 *
 * - GET   /birthdays         réglages, 30 prochains jours, statistiques
 * - PATCH /birthdays/config  annonce, rôle, cadeau, rappel, calendrier
 * - POST  /birthdays/role    crée le rôle d'anniversaire et l'enregistre
 * - POST  /birthdays/panel   publie le message permanent d'inscription
 * - POST  /birthdays/test    envoie une annonce d'essai au nom de l'admin
 * - GET   /birthdays/calendar.png  aperçu de l'image du calendrier du mois
 *
 * Aucune route n'écrit la date d'un membre : chacun saisit la sienne depuis
 * Discord. L'activation passe par la page Modules, et la garde des segments
 * ferme ces routes quand le module est éteint.
 */
import { Hono, type Context } from 'hono';
import { type Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import { checkSharedRateLimit } from '../../shared.js';
import {
  renderCalendarPreview,
} from '../../../services/features/birthdayService.js';
import { fail, guildRoute, send } from '../../hono/dashboard/kit.js';

type Refusal = { code: string; message: string };

const REFUSALS = {
  forbidden: { code: 'bday_forbidden', message: 'Permissions insuffisantes' },
  rateLimited: { code: 'bday_rate_limited', message: 'Trop d\'essais. Réessayez dans une minute.' },
  guildNotFound: { code: 'bday_guild_not_found', message: 'Serveur Discord introuvable.' },
  channelRequired: { code: 'bday_channel_required', message: 'Choisissez d\'abord un salon d\'annonce.' },
  channelUnavailable: { code: 'bday_channel_unavailable', message: 'Salon introuvable ou fermé au bot.' },
  notMember: { code: 'bday_not_member', message: 'Vous n\'êtes pas membre de ce serveur.' },
  roleBusy: { code: 'bday_role_busy', message: 'Une création de rôle est déjà en cours sur ce serveur.' },
} satisfies Record<string, Refusal>;

function refuse(c: Context, status: number, refusal: Refusal, params?: Record<string, string | number>): Response {
  return send(c, { error: refusal.message, code: refusal.code, ...(params ? { params } : {}) }, status);
}

/** L'image se dessine à chaque demande : quelques aperçus par minute suffisent. */
const calendarRateLimiter = new Map<string, number[]>();

export function createBirthdaysRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';
  const gate = guildRoute(client);

  // Aperçu du calendrier : la même image que le salon, membres qui l'acceptent seulement.
  router.get(`${base}/birthdays/calendar.png`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    if (!(await checkSharedRateLimit(`bday-calendar:${guildId}`, 6, 60_000, calendarRateLimiter))) {
      return refuse(c, 429, REFUSALS.rateLimited);
    }
    try {
      const image = await renderCalendarPreview(client, guildId);
      return c.body(new Uint8Array(image), 200, { 'Content-Type': 'image/png', 'Cache-Control': 'no-store' });
    } catch (err) {
      logger.error('BirthdaysAPI', 'Error rendering birthday calendar preview:', err);
      return fail(c, err, 'Erreur lors du rendu du calendrier', 'BirthdaysAPI');
    }
  });

  return router;
}
