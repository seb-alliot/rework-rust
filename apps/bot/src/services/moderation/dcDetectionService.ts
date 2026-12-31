import prisma from '../../utils/db.js';

import { computeCrossServerLinkSignals } from './crossServerLinkService.js';
import {
  runDeepAnalysis,
  computeWeightedScore,
  loadSignalWeights,
  assessWithLearnedModel,
  blendScore,
  resolveInviteSponsor,
  findBotIds,
  type DcSignal,
  type LearnedAssessment,
} from './dc/index.js';
import {
  resolveGuildLocale,
} from '../../utils/i18n.js';

// ─── Constantes de seuils ─────────────────────────────────────────────────────
const ACCOUNT_CREATION_PROXIMITY_MS = 15 * 60 * 1000;
const JOIN_TO_ACCOUNT_CREATION_PROXIMITY_MS = 3 * 24 * 60 * 60 * 1000;
const USERNAME_SIMILARITY_THRESHOLD = 0.75;
const JOIN_PROXIMITY_MS = 10 * 60 * 1000;
// 24h entre deux alertes pour le même membre
const _AVATAR_DEFAULT_HASH_PREFIX = 'a_';
// Au-delà de ce nombre de membres arrivés via le même code d'invitation, on considère
// qu'il s'agit d'une invitation générale/publique : le lien « invité par X » n'est alors
// plus un signal fiable de double-compte et ne doit pas compter dans la détection.
const GENERAL_INVITE_USES_THRESHOLD = 10;

// ─── Types ────────────────────────────────────────────────────────────────────
export type DetectionReason = {
  type:
    | 'young_account'
    | 'creation_proximity'
    | 'username_similarity'
    | 'invite_link'
    | 'join_proximity'
    | 'shared_avatar'
    | 'shared_locale'
    | 'low_activity_pair'
    | 'role_pattern'
    | 'sequential_ids'
    // ── Nouveaux critères ──
    | 'banned_alt'
    | 'invite_loop'
    | 'repeat_rejoiner'
    | 'shared_sanction_history'
    | 'inviter_is_suspected_dc'
    | 'no_profile_picture'
    | 'cross_server_alt'
    | 'cross_server_link'
    | 'username_numeric_suffix'
    | 'same_inviter_multiple'
    // ── Signaux intelligents (analyse profonde) ──
    | 'stylometry_match'
    | 'ngram_match'
    | 'activity_heatmap'
    | 'temporal_exclusivity'
    | 'cadence_match'
    | 'daily_pattern'
    | 'mention_network'
    | 'never_interact'
    | 'shared_ip'
    | 'ip_subnet'
    | 'device_fingerprint'
    | 'oauth_connections'
    | 'voice_alternation';
  label: string;
  score: number; // 0-100 confidence
  matchedUserId?: string;
  detail?: string;
};

export type DetectionEvidence = {
  userId: string;
  reasons: DetectionReason[];
  suspectedAlts: string[];
  totalScore: number;
  detectedAt: string;
  /** Score des seules heuristiques, avant mélange avec le modèle appris. */
  heuristicScore?: number;
  learned?: LearnedAssessment | null;
};

// ─── Utilitaires ──────────────────────────────────────────────────────────────
function formatAgeLabel(durationMs: number): string {
  const totalSeconds = Math.max(1, Math.floor(durationMs / 1000));
  const days = Math.floor(totalSeconds / 86400);
  const hours = Math.floor((totalSeconds % 86400) / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  const parts: string[] = [];
  if (days > 0) parts.push(`${days} jour${days > 1 ? 's' : ''}`);
  if (hours > 0) parts.push(`${hours} heure${hours > 1 ? 's' : ''}`);
  if (minutes > 0) parts.push(`${minutes} minute${minutes > 1 ? 's' : ''}`);
  if (seconds > 0 && parts.length === 0) parts.push(`${seconds} seconde${seconds > 1 ? 's' : ''}`);
  return parts.join(' ');
}

function levenshteinDistance(s1: string, s2: string): number {
  const len1 = s1.length;
  const len2 = s2.length;
  const matrix: number[][] = [];
  for (let i = 0; i <= len1; i++) matrix[i] = [i];
  for (let j = 0; j <= len2; j++) matrix[0][j] = j;
  for (let i = 1; i <= len1; i++) {
    for (let j = 1; j <= len2; j++) {
      const cost = s1[i - 1] === s2[j - 1] ? 0 : 1;
      matrix[i][j] = Math.min(matrix[i - 1][j] + 1, matrix[i][j - 1] + 1, matrix[i - 1][j - 1] + cost);
    }
  }
  return matrix[len1][len2];
}

function getSimilarityScore(s1: string, s2: string): number {
  const distance = levenshteinDistance(s1.toLowerCase(), s2.toLowerCase());
  const maxLen = Math.max(s1.length, s2.length);
  if (maxLen === 0) return 1.0;
  return 1.0 - distance / maxLen;
}

function extractUsernameBase(username: string): string {
  return username.toLowerCase().replace(/[0-9_.-]+$/g, '');
}

function areDiscordIdsSequential(id1: string, id2: string): boolean {
  try {
    const n1 = BigInt(id1);
    const n2 = BigInt(id2);
    const diff = n1 > n2 ? n1 - n2 : n2 - n1;
    return diff < BigInt(5 * 1000 * 4096);
  } catch { return false; }
}

// ─── Scoring commun (arrivée et recalcul dashboard) ───────────────────────────

/**
 * Un bot ne peut pas être le double compte d'un membre : ceux qui se glissent
 * parmi les suspects (proximité d'arrivée, invitation…) sont retirés, avec les
 * signaux qui les désignent. Sinon le bouton « Lier les comptes » proposait de
 * lier le membre à un bot.
 */
async function dropBotAlts(guildId: string, reasons: DetectionReason[], suspectedAlts: Set<string>): Promise<void> {
  const bots = await findBotIds(guildId, [...suspectedAlts]);
  if (bots.size === 0) return;
  for (const id of bots) suspectedAlts.delete(id);
  for (let i = reasons.length - 1; i >= 0; i--) {
    const matched = reasons[i].matchedUserId;
    if (matched && bots.has(matched)) reasons.splice(i, 1);
  }
}

/** Score heuristique pondéré, puis mélange avec le modèle appris des décisions staff. */
async function scoreReasons(guildId: string, reasons: DetectionReason[]) {
  const weights = await loadSignalWeights(guildId).catch(() => ({}));
  const scoreResult = computeWeightedScore(reasons as DcSignal[], weights);
  const learned = await assessWithLearnedModel(guildId, reasons as DcSignal[], scoreResult.distinctFamilies)
    .catch(() => null);
  const totalScore = learned
    ? blendScore(scoreResult.totalScore, learned.probability, learned.confidence)
    : scoreResult.totalScore;
  return { scoreResult, heuristicScore: scoreResult.totalScore, totalScore, learned };
}

// ─── Recalcul de l'évidence depuis la DB (endpoint dashboard) ─────────────────
// `deep: false` saute l'analyse profonde (messages, vocal, technique) : la liste
// du dashboard calcule les preuves de tous les suspects d'un coup et dépassait
// son délai avec elle.
export async function getDetectionEvidence(
  guildId: string,
  userId: string,
  { deep = true }: { deep?: boolean } = {},
): Promise<DetectionEvidence | null> {
  const profile = await prisma.memberProfile.findUnique({
    where: { guildId_userId: { guildId, userId } },
    select: { userId: true, username: true, accountCreatedAt: true, guildJoinedAt: true, locale: true, avatarUrl: true, messageCount: true, isSuspectedDC: true }
  });
  if (!profile) return null;

  const reasons: DetectionReason[] = [];
  const suspectedAlts = new Set<string>();

  const EVIDENCE_YOUNG_THRESHOLD_MS = 30 * 24 * 60 * 60 * 1000;
  if (profile.accountCreatedAt && profile.guildJoinedAt) {
    const ageMs = profile.guildJoinedAt.getTime() - profile.accountCreatedAt.getTime();
    if (ageMs >= 0 && ageMs < EVIDENCE_YOUNG_THRESHOLD_MS) {
      const score = ageMs < 3600_000 ? 40 : ageMs < JOIN_TO_ACCOUNT_CREATION_PROXIMITY_MS ? 25 : 15;
      reasons.push({
        type: 'young_account', label: `Compte créé ${formatAgeLabel(ageMs)} avant l'arrivée`,
        score,
        detail: `Création: ${profile.accountCreatedAt.toISOString()}, Arrivée: ${profile.guildJoinedAt.toISOString()}`,
      });
    }
  }

  const invite = await prisma.memberInvite.findFirst({ where: { guildId, userId }, orderBy: { joinedAt: 'desc' } });
  // Ignore les invitations très utilisées (probablement générales/publiques) : voir GENERAL_INVITE_USES_THRESHOLD.
  const inviteIsGeneral = invite?.inviteCode
    ? (await prisma.memberInvite.count({ where: { guildId, inviteCode: invite.inviteCode } })) >= GENERAL_INVITE_USES_THRESHOLD
    : false;
  // Même remontée qu'à l'arrivée : une invitation créée par un bot désigne son demandeur, ou personne.
  const sponsor = invite && !inviteIsGeneral
    ? await resolveInviteSponsor(guildId, { code: invite.inviteCode, inviterId: invite.inviterId })
    : null;
  if (sponsor && sponsor.sponsorId !== userId) {
    reasons.push({ type: 'invite_link', label: `Invité par <@${sponsor.sponsorId}>`, score: 20, matchedUserId: sponsor.sponsorId });
    suspectedAlts.add(sponsor.sponsorId);
  }

  if (profile.accountCreatedAt) {
    const near = await prisma.memberProfile.findMany({
      where: {
        guildId, userId: { not: userId },
        accountCreatedAt: { gte: new Date(profile.accountCreatedAt.getTime() - ACCOUNT_CREATION_PROXIMITY_MS), lte: new Date(profile.accountCreatedAt.getTime() + ACCOUNT_CREATION_PROXIMITY_MS) }
      }, take: 10
    });
    for (const p of near) {
      const diffMs = Math.abs((p.accountCreatedAt?.getTime() ?? 0) - profile.accountCreatedAt.getTime());
      reasons.push({ type: 'creation_proximity', label: `Compte créé à ${formatAgeLabel(diffMs)} de <@${p.userId}>`, score: diffMs < 60_000 ? 50 : 35, matchedUserId: p.userId });
      suspectedAlts.add(p.userId);
    }
  }

  if (profile.username) {
    const base = extractUsernameBase(profile.username);
    const others = await prisma.memberProfile.findMany({
      where: { guildId, userId: { not: userId }, username: { not: null } }, take: 200, orderBy: { guildJoinedAt: 'desc' }
    });
    for (const o of others) {
      if (!o.username) continue;
      const sim = getSimilarityScore(profile.username, o.username);
      if (sim >= USERNAME_SIMILARITY_THRESHOLD) {
        reasons.push({ type: 'username_similarity', label: `Pseudo similaire à <@${o.userId}> - ${Math.round(sim * 100)}%`, score: Math.round(sim * 40), matchedUserId: o.userId });
        suspectedAlts.add(o.userId);
      } else if (base.length >= 3 && extractUsernameBase(o.username) === base) {
        reasons.push({ type: 'username_similarity', label: `Base de pseudo identique à <@${o.userId}> ("${base}")`, score: 30, matchedUserId: o.userId });
        suspectedAlts.add(o.userId);
      }
    }
  }

  if (profile.guildJoinedAt) {
    const nearJoin = await prisma.memberProfile.findMany({
      where: {
        guildId, userId: { not: userId },
        guildJoinedAt: { gte: new Date(profile.guildJoinedAt.getTime() - JOIN_PROXIMITY_MS), lte: new Date(profile.guildJoinedAt.getTime() + JOIN_PROXIMITY_MS) }
      }, take: 5
    });
    for (const j of nearJoin) {
      const diffMs = Math.abs((j.guildJoinedAt?.getTime() ?? 0) - profile.guildJoinedAt.getTime());
      if (!suspectedAlts.has(j.userId)) {
        reasons.push({ type: 'join_proximity', label: `Arrivée à ${formatAgeLabel(diffMs)} de <@${j.userId}>`, score: 15, matchedUserId: j.userId });
        suspectedAlts.add(j.userId);
      }
    }
  }

  for (const altId of [...suspectedAlts]) {
    if (areDiscordIdsSequential(userId, altId)) {
      reasons.push({ type: 'sequential_ids', label: `IDs séquentiels avec <@${altId}>`, score: 40, matchedUserId: altId });
    }
  }

  // Re-check repeat rejoiner
  const joinCount = await prisma.memberInvite.count({ where: { guildId, userId } });
  if (joinCount >= 2) {
    reasons.push({ type: 'repeat_rejoiner', label: `A rejoint ${joinCount} fois le serveur`, score: joinCount >= 4 ? 40 : 30 });
  }

  // Liens déjà posés sur d'autres serveurs de l'instance : même signal qu'à l'arrivée.
  const crossLinkSignals = await computeCrossServerLinkSignals(guildId, userId, await resolveGuildLocale(guildId)).catch(() => [] as DcSignal[]);
  for (const s of crossLinkSignals) {
    reasons.push({ type: s.type, label: s.label, score: s.score, matchedUserId: s.matchedUserId, detail: s.detail });
    if (s.matchedUserId) suspectedAlts.add(s.matchedUserId);
  }

  await dropBotAlts(guildId, reasons, suspectedAlts);

  // Analyse profonde (comportemental, technique, vocal, pattern quotidien) - tout en base.
  const deepSignals = deep
    ? await runDeepAnalysis(guildId, userId, Array.from(suspectedAlts)).catch(() => [] as DcSignal[])
    : [];
  for (const s of deepSignals) {
    reasons.push({ type: s.type, label: s.label, score: s.score, matchedUserId: s.matchedUserId, detail: s.detail });
    if (s.matchedUserId) suspectedAlts.add(s.matchedUserId);
  }

  if (reasons.length === 0) {
    if (!profile.isSuspectedDC) return null;
    reasons.push({
      type: 'young_account',
      label: 'Marqué comme suspect par un scan précédent',
      score: 10,
      detail: "Ce membre a été signalé lors d'un scan de détection. Les conditions exactes ne sont plus reproductibles (seuil ou données modifiées depuis).",
    });
  }

  const { heuristicScore, totalScore, learned } = await scoreReasons(guildId, reasons);

  return {
    userId, reasons, suspectedAlts: Array.from(suspectedAlts),
    totalScore,
    detectedAt: new Date().toISOString(),
    heuristicScore, learned,
  };
}
