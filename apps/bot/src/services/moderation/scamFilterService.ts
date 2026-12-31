import { createHash } from 'node:crypto';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { fetchExternal } from '../../utils/http.js';
import { analyzeImage, hammingDistance, PHASH_MATCH_THRESHOLD, serializeFingerprint } from './imageForensics.js';
import { invalidateVisionCache } from './visionService.js';
import { compactOcrText } from './scamHeuristics.js';
import { promoteImageIfWidespread, recordScamSignals } from './scamDatasetService.js';
import { detectScam, type ScamDetection } from './phishingFeedService.js';
import { readImageText } from './ocrService.js';

export { detectScam, type ScamDetection };

// ── Base d'images d'arnaques (hash exact + empreinte perceptuelle) ───────────

const MAX_IMAGE_BYTES = 10 * 1024 * 1024;
type FetchedImage = {
  name: string;
  sha256: string;
  phash: string | null;
  /** Empreinte Kotbo Vision v2 sérialisée. */
  fingerprint: string | null;
  thumb: string | null;
  qr: boolean;
  /** Texte lu dans l'image ; null si l'OCR n'a pas été demandé ou a échoué. */
  ocrText: string | null;
};

/**
 * Télécharge une image et en calcule les empreintes.
 *
 * Le SHA-256 attrape le repost à l'identique ; l'empreinte perceptuelle
 * attrape la même image recompressée ou légèrement recadrée, ce qui est le
 * mode de rediffusion réel des captures d'arnaque. Le texte lu par OCR couvre
 * le reste : la capture photographiée, que ni l'un ni l'autre ne reconnaît.
 */
async function fetchAndAnalyze(url: string, name: string, withOcr: boolean, withThumb = false): Promise<FetchedImage | null> {
  try {
    const res = await fetchExternal(url, {}, 5_000);
    if (!res.ok) return null;
    const buf = await res.arrayBuffer();
    if (buf.byteLength === 0 || buf.byteLength > MAX_IMAGE_BYTES) return null;

    const buffer = Buffer.from(buf);
    const sha256 = createHash('sha256').update(buffer).digest('hex');
    const analysis = await analyzeImage(buffer, { thumb: withThumb });
    const ocrText = withOcr ? await readImageText(buffer) : null;

    return {
      name,
      sha256,
      phash: analysis?.phash ?? null,
      fingerprint: analysis ? serializeFingerprint(analysis.fingerprint) : null,
      thumb: analysis?.thumb ?? null,
      qr: analysis?.qr.detected ?? false,
      ocrText,
    };
  } catch {
    return null;
  }
}

type ImageSource = 'HONEYPOT' | 'MANUAL' | 'QR' | 'OCR';

/**
 * Enregistre une image analysée, ses empreintes et le texte qu'on y a lu.
 * Retourne false si l'image ne porte aucun indice d'arnaque.
 */
async function storeScamImage(
  guildId: string,
  image: FetchedImage,
  source: ImageSource,
  addedBy: string | null,
  countRepeat: boolean
): Promise<boolean> {
  try {
    // Domaines et texte lus dans la capture rejoignent le jeu de données.
    const signals = image.ocrText ? await recordScamSignals(guildId, image.ocrText, 'OCR', { countRepeat }) : null;
    // Le salon piège reçoit aussi des mèmes et des GIF : sans QR ni texte
    // d'arnaque, l'image ne prouve rien et bloquerait tous ceux qui la repostent.
    if (source !== 'MANUAL' && !image.qr && !signals?.textRecorded && !signals?.domains.length) return false;

    const ocrText = image.ocrText ? compactOcrText(image.ocrText) : null;
    await prisma.scamImageHash.upsert({
      where: { guildId_hash: { guildId, hash: image.sha256 } },
      create: {
        guildId,
        hash: image.sha256,
        phash: image.phash,
        fingerprint: image.fingerprint,
        thumb: image.thumb,
        filename: image.name,
        source,
        addedBy,
        ocrText,
      },
      // Une entrée créée avant l'ajout du perceptuel, de l'OCR ou de
      // l'empreinte v2 peut être complétée.
      update: {
        ...(image.phash ? { phash: image.phash } : {}),
        ...(image.fingerprint ? { fingerprint: image.fingerprint } : {}),
        ...(image.thumb ? { thumb: image.thumb } : {}),
        ...(ocrText ? { ocrText } : {}),
      },
    });
    await promoteImageIfWidespread(image.sha256, image.phash, image.name, image.fingerprint, image.thumb);
    return true;
  } catch (err) {
    logger.error('ScamFilter', `Enregistrement du hash d'image impossible (${guildId})`, err);
    return false;
  }
}

/**
 * Variante par URL, pour le rattrapage des transcripts honeypot. Retourne false
 * si l'image n'est plus téléchargeable (lien CDN expiré, message supprimé).
 */
export async function recordScamImageFromUrl(guildId: string, url: string, name: string): Promise<boolean> {
  const image = await fetchAndAnalyze(url, name, true, true);
  if (!image) return false;
  const stored = await storeScamImage(guildId, image, 'HONEYPOT', null, false);
  if (stored) {
    invalidatePhashCache(guildId);
    invalidateVisionCache(guildId);
  }
  return stored;
}

// Les empreintes perceptuelles ne se comparent pas en SQL : la distance de
// Hamming se calcule en mémoire. La base par serveur reste petite (quelques
// milliers d'entrées au plus), on la garde en cache court.
const PHASH_CACHE_TTL_MS = 5 * 60 * 1000;
const PHASH_LIMIT = 5000;
const phashCache = new Map<string, { rows: { phash: string; filename: string | null; hash: string }[]; expiresAt: number }>();

function invalidatePhashCache(guildId: string): void {
  phashCache.delete(guildId);
}

async function loadKnownPhashes(guildId: string) {
  const cached = phashCache.get(guildId);
  if (cached && cached.expiresAt > Date.now()) return cached.rows;

  const rows = await prisma.scamImageHash.findMany({
    where: { phash: { not: null }, OR: [{ guildId }, { guildId: null }] },
    select: { hash: true, phash: true, filename: true },
    take: PHASH_LIMIT,
  });

  const usable = rows.filter((r): r is { hash: string; phash: string; filename: string | null } => r.phash !== null);
  phashCache.set(guildId, { rows: usable, expiresAt: Date.now() + PHASH_CACHE_TTL_MS });
  return usable;
}

export type ScamImageMatch = {
  hash: string;
  filename: string | null;
  /** EXACT = octets identiques, PERCEPTUAL = même image recompressée/recadrée. */
  kind: 'EXACT' | 'PERCEPTUAL';
  distance?: number;
};

/**
 * Compare des images déjà analysées aux empreintes connues (serveur + globales).
 * Les images sont passées en paramètre pour n'être téléchargées qu'une fois par
 * message, quel que soit le nombre de contrôles qui s'y intéressent.
 */
export async function matchKnownScamImages(
  guildId: string,
  images: FetchedImage[]
): Promise<ScamImageMatch | null> {
  if (images.length === 0) return null;

  // 1. Correspondance exacte : la moins chère, on la tente d'abord.
  const exact = await prisma.scamImageHash.findFirst({
    where: {
      hash: { in: images.map((i) => i.sha256) },
      OR: [{ guildId }, { guildId: null }],
    },
    select: { hash: true, filename: true },
  });
  if (exact) return { ...exact, kind: 'EXACT' };

  // 2. Correspondance perceptuelle.
  const known = await loadKnownPhashes(guildId);
  if (known.length === 0) return null;

  for (const image of images) {
    if (!image.phash) continue;
    for (const row of known) {
      const distance = hammingDistance(image.phash, row.phash);
      if (distance <= PHASH_MATCH_THRESHOLD) {
        return { hash: row.hash, filename: row.filename, kind: 'PERCEPTUAL', distance };
      }
    }
  }

  return null;
}
