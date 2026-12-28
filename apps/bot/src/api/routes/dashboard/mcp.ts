import { Hono } from 'hono';
import { createMiddleware } from 'hono/factory';
import type { Client } from 'discord.js';
import { getMcpConnectionLogs } from '../../mcp/mcpServer.js';
import { fail, guildRoute, readBody, send } from '../../hono/dashboard/kit.js';
import { getCachedFeatureAccess } from './featureGate.js';
import prisma from '../../../utils/db.js';
import { MCP_TONE_MAX } from '../../mcp/guides.js';

export function createMcpKeysRouter(client: Client) {
  const router = new Hono();
  const base = '/api/dashboard/guilds/:guildId';

  // Une clé agit avec les droits de ses permissions : seuls un administrateur
  // ou un rôle à qui le Centre de gestion a donné « Configurer » sur la
  // fonctionnalité des clés MCP peuvent la gérer. Strictement `true` : l'absence
  // de règle ne doit jamais ouvrir la page.
  const adminOnly = createMiddleware(async (c, next) => {
    const access = c.var.effectiveAccess;
    const allowed = access.canManageSettings
      || (await getCachedFeatureAccess(client, c.req.param('guildId')!, access, c.var.dashboardUser.userId)).mcp_integrations?.canConfigure === true;
    if (!allowed) {
      return send(c, { error: 'Réservé aux administrateurs du dashboard ou aux rôles autorisés.' }, 403);
    }
    await next();
  });
  const gate = [...guildRoute(client), adminOnly] as const;

  router.get(`${base}/mcp-logs`, ...gate, (c) => send(c, { logs: getMcpConnectionLogs(c.req.param('guildId')) }));

  router.get(`${base}/mcp-tone`, ...gate, async (c) => {
    const guild = await prisma.guild.findUnique({ where: { id: c.req.param('guildId') }, select: { mcpTone: true } });
    return send(c, { tone: guild?.mcpTone ?? '', max: MCP_TONE_MAX });
  });

  router.put(`${base}/mcp-tone`, ...gate, async (c) => {
    try {
      const body = await readBody<{ tone?: string }>(c);
      if (typeof body?.tone !== 'string' || body.tone.length > MCP_TONE_MAX) {
        return send(c, { error: `Texte requis (${MCP_TONE_MAX} caractères au plus).` }, 400);
      }
      const tone = body.tone.trim();
      await prisma.guild.update({ where: { id: c.req.param('guildId') }, data: { mcpTone: tone || null } });
      return send(c, { tone, max: MCP_TONE_MAX });
    } catch (error) {
      return fail(c, error, "Erreur lors de l'enregistrement du ton", 'MCPKeyRoutes');
    }
  });

  return router;
}
