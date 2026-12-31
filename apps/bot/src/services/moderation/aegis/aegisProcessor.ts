/**
 * Traitement d'un job de la file AegisAI : note (`/scan`), statistiques,
 * décision de modération et modules dérivés.
 *
 * Une panne d'AegisAI ne laisse pas passer une insulte évidente : la liste de
 * mots bannis du serveur prend le relais et envoie le message en revue (jamais
 * d'action automatique sur ce seul repli).
 */
import { logger } from '../../../utils/logger.js';
import { AegisUnavailableError, getAegisClient, type EmotionResult } from './aegisClient.js';
import { chunkText, textFingerprint } from './aegisText.js';

// ── Cache des notes ─────────────────────────────────────────────────────────
// Un raid copie-colle le même texte des centaines de fois : une note suffit.
// La clé porte `save` : un texte noté sans partage n'est pas réputé partagé.

const RESULT_TTL_MS = 10 * 60_000;
const RESULT_MAX = 5000;
const scanCache = new Map<string, { value: Notes; at: number }>();

function cached(key: string): Notes | undefined {
  const hit = scanCache.get(key);
  if (!hit) return undefined;
  if (Date.now() - hit.at > RESULT_TTL_MS) {
    scanCache.delete(key);
    return undefined;
  }
  return hit.value;
}

function remember(key: string, value: Notes): void {
  scanCache.set(key, { value, at: Date.now() });
  if (scanCache.size > RESULT_MAX) scanCache.delete(scanCache.keys().next().value!);
}

/** Les modèles à interroger ; chacun se coupe indépendamment. */
export type Models = { toxicity: boolean; emotion: boolean };
export type Notes = { toxicity?: number; emotion?: EmotionResult };

async function noteChunk(text: string, save: boolean, models: Models): Promise<Notes> {
  const api = getAegisClient();
  // Les deux modèles d'un coup : `/scan` évite un second appel.
  if (models.toxicity && models.emotion) return api.scan(text, save);
  if (models.toxicity) return api.analyze(text, save);
  return { emotion: await api.emotion(text) };
}

/**
 * Notes d'un texte : la pire toxicité de ses morceaux (le modèle dilue un long
 * texte), l'émotion du premier. On s'arrête dès qu'un morceau franchit le
 * seuil automatique, ou tout de suite sans toxicité à chercher.
 */
export async function scanText(text: string, save: boolean, autoThreshold: number, models: Models): Promise<Notes> {
  if (!models.toxicity && !models.emotion) return {};
  const key = `${Number(save)}${Number(models.toxicity)}${Number(models.emotion)}:${textFingerprint(text)}`;
  const hit = cached(key);
  if (hit) return hit;
  let result: Notes | null = null;
  for (const chunk of chunkText(text)) {
    const note = await noteChunk(chunk, save, models);
    if (!result) result = note;
    else if (note.toxicity !== undefined && note.toxicity > (result.toxicity ?? 0)) result = { toxicity: note.toxicity, emotion: result.emotion };
    if (!models.toxicity || (result.toxicity ?? 0) * 100 >= autoThreshold) break;
  }
  remember(key, result!);
  return result!;
}

// ── Sujets ──────────────────────────────────────────────────────────────────

const TOPIC_PAUSE_MS = 60_000;
const topicCache = new Map<string, string[]>();
let topicsPausedUntil = 0;

/** Sujets d'un texte, ou null si `/topic` ne répond pas (mis en pause une minute). */
export async function classifyTopics(text: string): Promise<string[] | null> {
  const key = textFingerprint(text);
  const hit = topicCache.get(key);
  if (hit) return hit;
  if (Date.now() < topicsPausedUntil) return null;
  try {
    const topics = await getAegisClient().topic(chunkText(text)[0] ?? text);
    topicCache.set(key, topics);
    if (topicCache.size > RESULT_MAX) topicCache.delete(topicCache.keys().next().value!);
    return topics;
  } catch (error) {
    topicsPausedUntil = Date.now() + TOPIC_PAUSE_MS;
    if (!(error instanceof AegisUnavailableError)) logger.warn('AegisAI', 'Sujets indisponibles :', error);
    return null;
  }
}
