import { OpenAPIHono, createRoute, z } from '@hono/zod-openapi';
import {
  getDiscordClientId,
  getMissingOAuthConfig,
} from '../../shared.js';
import { configRateLimiter } from '../../limiters.js';
import { rateLimit } from '../middleware/rateLimit.js';

export const configRouter = new OpenAPIHono();

// ---------------------------------------------------------------------------
// GET /api/config
// ---------------------------------------------------------------------------

const configRoute = createRoute({
  method:  'get',
  path:    '/api/config',
  summary: 'Configuration publique du client Discord (OAuth)',
  tags:    ['Config'],
  responses: {
    200: {
      description: 'Configuration OAuth',
      content: {
        'application/json': {
          schema: z.object({ discordClientId: z.string() }),
        },
      },
    },
    429: {
      description: 'Trop de requêtes',
      content: { 'application/json': { schema: z.object({ error: z.string() }) } },
    },
    500: {
      description: 'Configuration OAuth invalide côté serveur',
      content: { 'application/json': { schema: z.object({ error: z.string(), missing: z.array(z.string()) }) } },
    },
  },
});

configRouter.use('/api/config', rateLimit(configRateLimiter, 30, 60 * 1000));
configRouter.openapi(configRoute, (c) => {
  const missingOAuth = getMissingOAuthConfig();
  if (missingOAuth.length > 0) {
    return c.json({
      error: 'Configuration OAuth invalide côté serveur.',
      missing: missingOAuth,
    }, 500);
  }
  return c.json({ discordClientId: getDiscordClientId() }, 200);
});
