import { Hono } from 'hono';
import type { Client } from 'discord.js';
import { logger } from '../../../utils/logger.js';
import { deleteSatisfactionReview, requestSatisfactionReviewDeletion } from '../../../services/features/ticketSatisfactionService.js';
import { fail, guildRoute, send } from '../../hono/dashboard/kit.js';
import { getCachedFeatureAccess } from './featureGate.js';

export function createSatisfactionRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/satisfaction';

  // Suppression : le répartiteur exige « Supprimer » sur Tickets (admin par défaut).
  router.delete(`${base}/:id`, ...guildRoute(client), async (c) => {
    try {
      const ok = await deleteSatisfactionReview(client, c.req.param('guildId')!, c.req.param('id')!);
      return ok ? send(c, { success: true }) : send(c, { error: 'Avis introuvable' }, 404);
    } catch (err) {
      logger.error('SatisfactionAPI', 'Error deleting review:', err);
      return fail(c, err, "Erreur lors de la suppression de l'avis", 'SatisfactionAPI');
    }
  });

  // Sans le droit de supprimer : demande aux administrateurs. Réservée à qui voit les avis.
  router.post(`${base}/:id/delete-request`, ...guildRoute(client), async (c) => {
    const guildId = c.req.param('guildId')!;
    try {
      const access = c.var.effectiveAccess;
      if (!access.canManageSettings) {
        const features = await getCachedFeatureAccess(client, guildId, access, c.var.dashboardUser.userId);
        if (!features.tickets?.canView && !features.ticket_reviews?.canView) return send(c, { error: 'Accès refusé' }, 403);
      }
      const ok = await requestSatisfactionReviewDeletion(client, guildId, c.req.param('id')!, c.var.dashboardUser.userId);
      return ok ? send(c, { success: true }) : send(c, { error: 'Avis introuvable' }, 404);
    } catch (err) {
      logger.error('SatisfactionAPI', 'Error requesting review deletion:', err);
      return fail(c, err, 'Erreur lors de la demande', 'SatisfactionAPI');
    }
  });

  return router;
}
