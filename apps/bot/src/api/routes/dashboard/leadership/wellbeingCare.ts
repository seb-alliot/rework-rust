/**
 * Liens de la cellule de suivi avec les membres : réponse au signaleur,
 * ressources d'aide, signaux de détresse et message permanent de signalement.
 */
import { Hono } from 'hono';
import type { Client } from 'discord.js';
import prisma from '../../../../utils/db.js';
import { logger } from '../../../../utils/logger.js';
import { getGuildName } from '../../../shared.js';
import { fail, guildRoute, readBody, send } from '../../../hono/dashboard/kit.js';
import {
  cleanPanelTemplate,
  cleanPanelText,
  cleanResources,
  resourcesMessage,
} from '../../../../services/staff/wellbeingReportPolicy.js';
import { wellbeingPanelMessage } from '../../../../commands/utility/wellbeing.js';
import { resolveGuildLocale } from '../../../../utils/i18n.js';
import { bodyText } from '../../../../utils/bodyText.js';
import { audit, findVisibleCase, recordEvents, resolveWellbeingRole, SNOWFLAKE_RE } from './wellbeingShared.js';

export function createWellbeingCareRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId/wellbeing';
  const gate = guildRoute(client);

  router.post(`${base}/cases/:caseId/send-resources`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const state = await resolveWellbeingRole(client, guildId, user.userId);
      if (!state.canWriteCases) return send(c, { error: 'Réservé à la cellule de suivi.' }, 403);
      const caseId = c.req.param('caseId');
      const existing = await findVisibleCase(guildId, caseId, user.userId);
      if (!existing) return send(c, { error: 'Dossier introuvable.' }, 404);
      if (!existing.subjectUserId) return send(c, { error: "Ce dossier n'est lié à aucun membre du serveur." }, 400);
      const resources = cleanResources(state.config?.resources);
      if (resources.length === 0) return send(c, { error: "Aucune ressource d'aide n'est enregistrée." }, 400);

      const target = await client.users.fetch(existing.subjectUserId).catch(() => null);
      const delivered = target
        ? await target.send({ content: resourcesMessage(getGuildName(client, guildId), resources), allowedMentions: { parse: [] } })
          .then(() => true, () => false)
        : false;
      if (!delivered) return send(c, { error: 'Message privé impossible : le membre les a peut-être fermés.' }, 409);

      await recordEvents(caseId, c, [{ type: 'RESOURCES_SENT', toValue: String(resources.length) }]);
      await prisma.wellbeingCase.update({ where: { id: caseId }, data: { lastActivityAt: new Date() } });
      return send(c, { ok: true });
    } catch (err) {
      logger.error('WellbeingAPI', 'Error sending resources:', err);
      return fail(c, err, "Erreur lors de l'envoi des ressources.", 'WellbeingAPI');
    }
  });

  // Message permanent dans un salon : écrire à la cellule d'un clic.
  router.post(`${base}/report-panel`, ...gate, async (c) => {
    const guildId = c.req.param('guildId');
    const user = c.var.dashboardUser;
    try {
      const state = await resolveWellbeingRole(client, guildId, user.userId);
      if (!state.canWriteCases) return send(c, { error: 'Réservé à la cellule de suivi.' }, 403);
      if (!state.config?.reportEnabled) {
        return send(c, { error: "Ouvrez d'abord les signalements Discord dans les réglages de la cellule." }, 400);
      }
      const body = await readBody<{ channelId?: string; template?: string; text?: string }>(c);
      const channelId = bodyText(body?.channelId, 20);
      const channel = SNOWFLAKE_RE.test(channelId) ? state.discordGuild?.channels.cache.get(channelId) : undefined;
      if (!channel || !channel.isSendable()) return send(c, { error: 'Salon introuvable ou fermé au bot.' }, 400);
      const locale = await resolveGuildLocale(guildId, state.discordGuild?.preferredLocale);
      // Un texte écrit par la cellule remplace celui du modèle ; les boutons restent.
      const text = cleanPanelText(body?.text);
      await channel.send(wellbeingPanelMessage(locale, cleanPanelTemplate(body?.template), text));
      await audit(client, c, guildId, 'Message Cellule de suivi', `Message permanent publié dans #${channel.name}${text ? ' (texte de la cellule)' : ''}.`);
      return send(c, { ok: true });
    } catch (err) {
      logger.error('WellbeingAPI', 'Error posting panel:', err);
      return fail(c, err, 'Erreur lors de la publication du message.', 'WellbeingAPI');
    }
  });

  return router;
}
