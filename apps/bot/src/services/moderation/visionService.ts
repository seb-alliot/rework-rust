/**
 * visionService.ts - Kotbo Vision, le filtre d'images d'arnaque.
 *
 * Chaque image postée (pièce jointe, embed, message transféré, sticker) est
 * comparée par empreinte (imageForensics) à trois registres :
 *  - le catalogue global, fait d'images confirmées sur plusieurs serveurs ;
 *  - le catalogue du serveur, alimenté par son honeypot et ses confirmations ;
 *  - les listes personnalisées, où le staff range ses propres images interdites.
 *
 * Correspondance certaine (copie exacte ou quasi identique) : message supprimé,
 * auteur sanctionné, et la variante rejoint le registre.
 * Correspondance incertaine (ressemblance, recadrage, capture, code QR d'un
 * nouveau venu) : signalée dans un salon de vérification où le staff tranche.
 * Le message reste en place, sauf si le serveur a choisi de le supprimer par
 * précaution. Sans salon de vérification, rien ne se passe : on n'agit pas sur
 * un doute que personne ne pourra lever.
 */

import { StickerFormatType, type Message } from 'discord.js';
import { createHash } from 'node:crypto';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { fetchExternal } from '../../utils/http.js';
import { tellRustBot } from '../core/askRustBot.js';
import {
  analyzeImage,
  compareFingerprints,
  parseFingerprint,
  serializeFingerprint,
  type FingerprintComparison,
  type ImageAnalysis,
  type ParsedFingerprint,
} from './imageForensics.js';
import { isTrustedImageUrl } from './trustedImageUrl.js';
import { promoteImageIfWidespread } from './scamDatasetService.js';

const MAX_IMAGE_BYTES = 10 * 1024 * 1024;
const MAX_IMAGES_PER_MESSAGE = 8;
/** Listes personnalisées par serveur. */
export const MAX_LISTS_PER_GUILD = 10;
/** Images ajoutées au plus en un envoi. */
export const MAX_IMAGES_PER_UPLOAD = 25;

// ── Collecte des images d'un message ────────────────────────────────────────

type ImageSource = { url: string; name: string; origin: 'attachment' | 'embed' | 'forward' | 'sticker' };

const IMAGE_EXTENSION = /\.(png|jpe?g|gif|webp|bmp|avif)(\?|$)/i;

function attachmentImages(attachments: Message['attachments'], origin: ImageSource['origin']): ImageSource[] {
  return [...attachments.values()]
    .filter((a) => a.contentType?.startsWith('image/') || IMAGE_EXTENSION.test(a.name))
    .map((a) => ({ url: a.url, name: a.name, origin }));
}

function embedImages(embeds: Message['embeds'], origin: ImageSource['origin']): ImageSource[] {
  const out: ImageSource[] = [];
  for (const embed of embeds) {
    // Le proxy Discord sert l'image même quand le site d'origine la retire.
    const image = embed.image?.proxyURL ?? embed.image?.url;
    if (image) out.push({ url: image, name: 'embed-image', origin });
    const thumb = embed.thumbnail?.proxyURL ?? embed.thumbnail?.url;
    if (thumb && thumb !== image) out.push({ url: thumb, name: 'embed-thumbnail', origin });
  }
  return out;
}

/**
 * Toutes les images d'un message, y compris celles d'un message transféré :
 * transférer un message d'un autre serveur est devenu le moyen le plus simple
 * de rediffuser une arnaque sans la reposter.
 */
export function collectImageSources(message: Message): ImageSource[] {
  const sources: ImageSource[] = [
    ...attachmentImages(message.attachments, 'attachment'),
    ...embedImages(message.embeds, 'embed'),
  ];
  for (const snapshot of message.messageSnapshots?.values() ?? []) {
    sources.push(...attachmentImages(snapshot.attachments, 'forward'), ...embedImages(snapshot.embeds, 'forward'));
  }
  for (const sticker of message.stickers.values()) {
    if (sticker.format === StickerFormatType.Lottie) continue;
    sources.push({ url: sticker.url, name: `sticker-${sticker.name}`, origin: 'sticker' });
  }
  const seen = new Set<string>();
  return sources.filter((s) => !seen.has(s.url) && seen.add(s.url)).slice(0, MAX_IMAGES_PER_MESSAGE);
}

export type AnalyzedImage = {
  source: ImageSource;
  buffer: Buffer;
  sha256: string;
  analysis: ImageAnalysis;
};

async function downloadImage(url: string): Promise<Buffer | null> {
  if (!isTrustedImageUrl(url)) return null;
  try {
    const res = await fetchExternal(url, {}, 5_000);
    if (!res.ok) return null;
    const buf = await res.arrayBuffer();
    if (buf.byteLength === 0 || buf.byteLength > MAX_IMAGE_BYTES) return null;
    return Buffer.from(buf);
  } catch {
    return null;
  }
}

export async function analyzeBuffer(buffer: Buffer, source: ImageSource, withThumb = false): Promise<AnalyzedImage | null> {
  const analysis = await analyzeImage(buffer, { thumb: withThumb });
  if (!analysis) return null;
  return { source, buffer, sha256: createHash('sha256').update(buffer).digest('hex'), analysis };
}

// ── Catalogue ───────────────────────────────────────────────────────────────

type CatalogEntry = {
  id: string;
  guildId: string | null;
  listId: string | null;
  status: 'BLOCKED' | 'ALLOWED';
  hash: string;
  filename: string | null;
  parentId: string | null;
  fp: ParsedFingerprint | null;
};

/** Le bot Rust compare les images avec son propre catalogue en mémoire : il le relit. */
export function invalidateVisionCache(guildId: string): void {
  tellRustBot('raid_protection', 'vision_catalogue', guildId);
}

const ENTRY_SELECT = { id: true, guildId: true, listId: true, status: true, hash: true, filename: true, fingerprint: true, parentId: true } as const;

function toEntry(row: { id: string; guildId: string | null; listId: string | null; status: string; hash: string; filename: string | null; fingerprint: string | null; parentId: string | null }): CatalogEntry {
  return {
    id: row.id,
    guildId: row.guildId,
    listId: row.listId,
    status: row.status === 'ALLOWED' ? 'ALLOWED' : 'BLOCKED',
    hash: row.hash,
    filename: row.filename,
    parentId: row.parentId,
    fp: parseFingerprint(row.fingerprint),
  };
}

// Une entrée ancienne (dHash seul, sans empreinte v2) ne compte qu'en copie
// exacte : son hash confondait presque toutes les captures de texte.
function compareEntry(image: AnalyzedImage, entry: CatalogEntry): FingerprintComparison | null {
  return entry.fp ? compareFingerprints(image.analysis.fingerprint, entry.fp) : null;
}

// ── Ajout d'images au catalogue (dashboard, menu contextuel) ────────────────

export type CatalogAddResult = { added: number; variants: number; duplicates: number; refused: number };

/**
 * Ajoute des images à une liste (ou au catalogue du serveur si listId est
 * null). Une image très proche d'une image déjà présente est rangée comme sa
 * variante ; une image illisible ou quasi unie est refusée, elle bloquerait
 * n'importe quel fond de couleur.
 */
export async function addImagesToCatalog(params: {
  guildId: string;
  listId: string | null;
  images: { buffer: Buffer; name: string }[];
  addedBy: string;
}): Promise<CatalogAddResult> {
  const result: CatalogAddResult = { added: 0, variants: 0, duplicates: 0, refused: 0 };
  const existing = await prisma.scamImageHash.findMany({
    where: { guildId: params.guildId, listId: params.listId, status: 'BLOCKED' },
    select: ENTRY_SELECT,
  });
  const known = existing.map(toEntry);

  for (const { buffer, name } of params.images.slice(0, MAX_IMAGES_PER_UPLOAD)) {
    const image = await analyzeBuffer(buffer, { url: '', name, origin: 'attachment' }, true);
    if (!image || image.analysis.fingerprint.flat) {
      result.refused++;
      continue;
    }
    if (known.some((k) => k.hash === image.sha256)) {
      result.duplicates++;
      continue;
    }
    const parent = known.find((k) => compareEntry(image, k)?.verdict === 'CERTAIN');
    try {
      const row = await prisma.scamImageHash.upsert({
        where: { guildId_hash: { guildId: params.guildId, hash: image.sha256 } },
        create: {
          guildId: params.guildId,
          listId: params.listId,
          parentId: parent?.id ?? null,
          hash: image.sha256,
          phash: image.analysis.phash,
          fingerprint: serializeFingerprint(image.analysis.fingerprint),
          thumb: image.analysis.thumb,
          filename: name.slice(0, 200),
          source: 'MANUAL',
          addedBy: params.addedBy,
        },
        // Déjà connue ailleurs sur le serveur (honeypot, autre liste) : elle
        // rejoint la liste choisie et redevient interdite.
        update: { listId: params.listId, status: 'BLOCKED' },
        select: ENTRY_SELECT,
      });
      known.push(toEntry(row));
      if (!params.listId) {
        await promoteImageIfWidespread(
          image.sha256,
          image.analysis.phash,
          name.slice(0, 200),
          serializeFingerprint(image.analysis.fingerprint),
          image.analysis.thumb
        ).catch(() => null);
      }
      if (parent) result.variants++;
      else result.added++;
    } catch (err) {
      logger.warn('Kotbo Vision', `Ajout impossible au catalogue (${params.guildId}): ${String(err)}`);
      result.refused++;
    }
  }
  invalidateVisionCache(params.guildId);
  return result;
}

/** Ajoute au catalogue les images d'un message (menu contextuel). */
export async function addMessageImagesToCatalog(message: Message, listId: string | null, addedBy: string): Promise<CatalogAddResult> {
  const sources = collectImageSources(message);
  const images: { buffer: Buffer; name: string }[] = [];
  for (const source of sources) {
    const buffer = await downloadImage(source.url);
    if (buffer) images.push({ buffer, name: source.name });
  }
  if (images.length === 0) return { added: 0, variants: 0, duplicates: 0, refused: sources.length };
  return addImagesToCatalog({ guildId: message.guildId!, listId, images, addedBy });
}
