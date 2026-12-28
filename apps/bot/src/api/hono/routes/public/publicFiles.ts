/**
 * Fichiers servis par lien signé : transcription de ticket (HTML) et pièces
 * jointes de preuve d'une sanction. La signature HMAC et l'expiration tiennent
 * lieu d'authentification.
 */
import { Hono } from 'hono';
import { logger } from '../../../../utils/logger.js';
import { authOf, send, underLimit } from './kit.js';
import { findPublicTranscript } from '../../../../services/features/transcriptStudioService.js';
import { SHARE_TOKEN_PATTERN } from '../../../../services/features/transcriptShare.js';

const publicTokenLimiter = new Map<string, number[]>();

export function createPublicFilesRouter(): Hono {
  const router = new Hono();

  // Lien public à jeton secret (/t/<jeton>) : révocable, avec expiration et, au choix, connexion Discord.
  // Jamais de cache partagé ni d'indexation : un lien révoqué doit cesser de servir aussitôt.
  router.get('/api/public/t/:token', async (c) => {
    c.header('Cache-Control', 'private, no-cache');
    c.header('X-Robots-Tag', 'noindex, nofollow');
    c.header('Referrer-Policy', 'no-referrer');
    if (!underLimit(c, publicTokenLimiter, 120, 60_000)) return send(c, { error: 'Trop de requêtes. Réessayez dans une minute.' }, 429);
    const token = c.req.param('token');
    if (!SHARE_TOKEN_PATTERN.test(token)) return send(c, { error: 'Lien introuvable' }, 404);
    try {
      const found = await findPublicTranscript(token);
      if (found.status === 'missing') return send(c, { error: 'Lien introuvable' }, 404);
      if (found.status === 'expired') return send(c, { error: 'Ce lien a expiré' }, 410);
      if (found.transcript.requireLogin && !(await authOf(c))) {
        return send(c, { error: 'Connectez-vous avec Discord pour voir cette transcription', code: 'login_required' }, 401);
      }
      c.header('ETag', found.transcript.etag);
      if (c.req.header('if-none-match') === found.transcript.etag) return c.body(null, 304);
      return c.body(JSON.stringify(found.transcript.body), 200, { 'Content-Type': 'application/json; charset=utf-8' });
    } catch (err: unknown) {
      logger.error('PublicAPI', `Error fetching shared transcript: ${err instanceof Error ? err.name : 'error'}`);
      return send(c, { error: 'Erreur interne du serveur' }, 500);
    }
  });

  return router;
}
