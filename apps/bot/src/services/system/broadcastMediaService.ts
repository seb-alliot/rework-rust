/**
 * Images des annonces globales. `rework-rust` les range et les sert ; le bot
 * n'en verifie que l'adresse, avant l'envoi, et compte leur usage.
 *
 * Une image d'embed doit avoir une adresse HTTP(S) publique et durable : Discord
 * ne lit pas les `data:`, et les liens `cdn.discordapp.com` signes expirent.
 */
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';

/** Incremente le compteur d'usage, sans jamais faire echouer l'envoi. */
export async function markBroadcastMediaUsed(urls: (string | null | undefined)[]): Promise<void> {
  const tokens = urls
    .map((url) => (url ? extractMediaToken(url) : null))
    .filter((token): token is string => Boolean(token));
  if (tokens.length === 0) return;
  try {
    await prisma.broadcastMedia.updateMany({
      where: { token: { in: tokens } },
      data: { usageCount: { increment: 1 } },
    });
  } catch (err) {
    logger.warn('BroadcastMedia', `Compteur d'usage non mis a jour: ${(err as Error).message}`);
  }
}

function extractMediaToken(url: string): string | null {
  const match = url.match(/\/api\/public\/broadcast-media\/([A-Za-z0-9_-]+)(?:\.[a-z]+)?(?:\?|$)/);
  return match?.[1] ?? null;
}

export interface ImageUrlCheck {
  ok: boolean;
  /** URL a utiliser reellement dans l'embed. */
  value: string | null;
  /** Message bloquant (ok=false) ou avertissement non bloquant (ok=true). */
  message?: string;
  severity?: 'error' | 'warning';
}

/**
 * Valide une URL destinee a `setImage` / `setThumbnail`.
 *
 * C'est ici que se joue le bug d'origine : sans ce garde-fou, une data URL ou
 * un lien CDN expirable partait vers des centaines de serveurs et n'affichait
 * qu'une vignette cassee, sans aucune trace cote Kotbo.
 */
export function checkEmbedImageUrl(raw: string | null | undefined): ImageUrlCheck {
  const value = raw?.trim();
  if (!value) return { ok: true, value: null };

  if (value.startsWith('data:')) {
    return {
      ok: false,
      value: null,
      severity: 'error',
      message: "Une image encodée en base64 (`data:`) n'est jamais chargée par Discord. Utilisez l'upload : Kotbo l'héberge et fournit un lien permanent.",
    };
  }

  let parsed: URL;
  try {
    parsed = new URL(value);
  } catch {
    return { ok: false, value: null, severity: 'error', message: "URL d'image invalide." };
  }

  if (parsed.protocol !== 'https:' && parsed.protocol !== 'http:') {
    return {
      ok: false,
      value: null,
      severity: 'error',
      message: `Protocole non supporté (${parsed.protocol}). Discord n'accepte que http(s).`,
    };
  }

  if (parsed.protocol === 'http:') {
    return {
      ok: true,
      value,
      severity: 'warning',
      message: 'Lien en HTTP non sécurisé : Discord peut refuser de le charger. Préférez HTTPS.',
    };
  }

  // Liens CDN Discord signes : valides quelques heures, puis 404 cote embed.
  const isDiscordCdn = /(^|\.)cdn\.discordapp\.com$/.test(parsed.hostname) ||
    /(^|\.)media\.discordapp\.net$/.test(parsed.hostname);
  if (isDiscordCdn && parsed.searchParams.has('ex') && parsed.searchParams.has('hm')) {
    const expiresHex = parsed.searchParams.get('ex') ?? '';
    const expiresAt = Number.parseInt(expiresHex, 16) * 1000;
    const expired = Number.isFinite(expiresAt) && expiresAt > 0 && expiresAt < Date.now();
    return {
      ok: false,
      value: null,
      severity: 'error',
      message: expired
        ? "Ce lien Discord a expiré : il affichera « Échec du chargement de l'image ». Uploadez l'image dans Kotbo pour obtenir un lien permanent."
        : "Les liens `cdn.discordapp.com` sont signés et expirent au bout de quelques heures. Uploadez l'image dans Kotbo pour obtenir un lien permanent.",
    };
  }

  return { ok: true, value };
}
