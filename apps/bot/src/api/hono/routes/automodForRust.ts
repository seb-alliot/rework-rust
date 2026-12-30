import type { Context, Hono } from 'hono';
import { recordScamSignals } from '../../../services/moderation/scamDatasetService.js';
import { recordScamImages, type ScamImageLink } from '../../../services/moderation/scamFilterService.js';
import { logger } from '../../../utils/logger.js';
import { isDiscordId } from './afterRustWrite.js';

type ReadJson = (c: Context) => Promise<Record<string, unknown>>;

/** Autant que `recordScamImagesFromMessage` en lit dans un message. */
const IMAGES_MAX = 5;

function lireImage(brute: unknown): ScamImageLink | null {
  const { url, name } = (brute ?? {}) as Record<string, unknown>;
  return typeof url === 'string' && typeof name === 'string' ? { url, name } : null;
}

/** Ce que l'automod, passé en Rust, demande encore à ce processus. */
export function registerAutomodRoutes(router: Hono, readJson: ReadJson): void {
  // { guildId, userId, content, images: [{ url, name }] } : ce qu'un membre a posté dans
  // le salon piège rejoint le jeu de données d'arnaques.
  router.post('/api/internal/automod/scam-sample', async (c) => {
    const { guildId, userId, content, images } = await readJson(c);
    const liens = Array.isArray(images) && images.length <= IMAGES_MAX ? images.map(lireImage) : [null];
    const lisibles = liens.filter((lien): lien is ScamImageLink => lien !== null);
    if (!isDiscordId(guildId) || !isDiscordId(userId) || typeof content !== 'string' || lisibles.length !== liens.length) {
      return c.json({ error: 'Message illisible.' }, 400);
    }
    // L'échec de l'un n'empêche pas l'autre, comme dans `honeypot.ts`.
    if (lisibles.length > 0) {
      await recordScamImages(guildId, userId, lisibles, 'HONEYPOT').catch((err) =>
        logger.error('Honeypot', `Enregistrement des images scam impossible (${guildId}):`, err)
      );
    }
    if (content) {
      await recordScamSignals(guildId, content, 'HONEYPOT').catch((err) =>
        logger.error('Honeypot', `Enregistrement des signaux scam impossible (${guildId}):`, err)
      );
    }
    return c.body(null, 204);
  });
}
