/**
 * Tournois du module Tournois (payant), organisés par le staff depuis le dashboard.
 *
 * Le brouillon devient public quand le staff le publie : le bot pose un message avec un
 * bouton d'inscription. Au lancement, les têtes de série se figent ; le staff saisit
 * ensuite les résultats, et le tableau (calculé par `@kotbo/shared`) avance tout seul.
 * Le tournoi se termine de lui-même quand la dernière phase est jouée.
 *
 * Toutes les écritures qui dépendent de l'état passent par le verrou de la ligne du
 * tournoi : une inscription ne se glisse pas après le lancement.
 */
import { AttachmentBuilder, MessageFlags, PermissionFlagsBits, type Client, type GuildBasedChannel, type Message, type ModalSubmitInteraction } from 'discord.js';
import {
  findTournamentMatch,
  normalizeTournamentResult,
  readTournamentPhases,
  tournamentResultOutcome,
  tournamentStatusAfterResult,
  type TournamentBoard,
  type TournamentResultError,
} from '@kotbo/shared';
import { kotboEventBus } from '@kotbo/core';
import prisma from '../../../utils/db.js';
import type { ActionInteraction } from '../../../utils/actionMenu.js';
import { logger } from '../../../utils/logger.js';
import { resolveGuildLocale } from '../../../utils/i18n.js';
import { fetchGuildChannel } from '../../../utils/panelMessage.js';
import { memberRoleIds } from '../../../utils/memberRoleIds.js';
import { isModuleEnabled } from '../../core/moduleGate.js';
import { broadcastDashboardStateChange } from '../../../api/shared/sharding.js';
import * as m from '../../../lib/paraglide/messages.js';
import { BOARD_IMAGE_NAME, JOIN_ACTION, LEAVE_ACTION, MY_MATCH_ACTION, TOURNEY_PREFIX, VOTE_ACTION, buildTournamentMessage } from './tournamentMessage.js';
import { renderTournamentBoard } from './tournamentBoardImage.js';
import { bracketPublicUrl, entrantContact, loadTournament, type LoadedTournament } from './tournamentLoad.js';
import { runTournamentDraw } from './tournamentDraw.js';
import {
  fillFromWaitlist,
  joinTournament,
  leaveTournament,
  lockTournament,
  notifyPromoted,
  type Applicant,
  type JoinResult,
} from './tournamentRegistration.js';
import { myMatchText } from './tournamentMyMatch.js';
import { castTournamentVote, syncTournamentVotes } from './tournamentVotes.js';
import { settleTournamentBet, voidForfeitedBets } from './tournamentBets.js';
import { areBetsAvailable } from '../../community/clanBetService.js';
import { syncMirrorEvent } from '../mirrorEvent.js';
import { tournamentMirrorEvent } from '../mirrorEventPlan.js';

export { TOURNEY_PREFIX, bracketPublicUrl, fillFromWaitlist, loadTournament };
export type { LoadedTournament };
export const TOURNAMENTS_MODULE = 'tournaments';

/**
 * Sans saisie depuis ce délai, un tournoi en cours n'est plus prolongé : son événement se
 * termine de lui-même au lieu de rester « en direct » pour un tournoi oublié.
 */
const EVENT_IDLE_MS = 48 * 60 * 60 * 1000;

/** Les inscriptions et les résultats rapprochés ne remettent le message à jour qu'une fois. */
const REFRESH_DELAY_MS = 5_000;

/** Raison des mises à jour poussées aux pages ouvertes du dashboard. */
const TOURNAMENT_UPDATED = 'tournament_updated';

/** Le bot peut-il joindre l'image ? Sans ce droit, Discord refuserait tout le message. */
function canAttachFiles(channel: GuildBasedChannel): boolean {
  const me = channel.guild.members.me;
  return !!me && (channel.permissionsFor(me)?.has(PermissionFlagsBits.AttachFiles) ?? false);
}

async function messageFor(loaded: LoadedTournament, channel: GuildBasedChannel) {
  const { tournament, entrants, waiters, board, draw } = loaded;
  const locale = await resolveGuildLocale(tournament.guildId);
  const started = tournament.status === 'RUNNING' || tournament.status === 'FINISHED';
  // Pendant un tirage en direct, les noms sortent dans leur propre message.
  const image = started && !draw && canAttachFiles(channel) ? await renderTournamentBoard(tournament.title, board, locale) : null;
  // Des paris sur un vote se gagneraient en votant : le tournoi de votes n'en propose pas.
  const betsAvailable = tournament.status === 'RUNNING' && !draw && !tournament.voteMinutes && (await areBetsAvailable(tournament.guildId));
  return {
    ...buildTournamentMessage(tournament, readTournamentPhases(tournament.phases), entrants, board, locale, bracketPublicUrl(tournament.guildId, tournament.id), {
      betsAvailable,
      waiters,
      hasImage: !!image,
      drawing: !!draw,
    }),
    files: image ? [new AttachmentBuilder(image, { name: BOARD_IMAGE_NAME })] : [],
  };
}

/** Poste le message du tournoi dans son salon, ou `null` si le bot ne peut pas y écrire. */
async function sendTournamentMessage(client: Client, loaded: LoadedTournament): Promise<Message | null> {
  const { tournament } = loaded;
  const channel = await fetchGuildChannel(client, tournament.guildId, tournament.channelId);
  if (!channel?.isTextBased() || !channel.isSendable()) return null;
  return channel.send({ ...(await messageFor(loaded, channel)), allowedMentions: { parse: [] } }).catch((error: unknown) => {
    logger.error('Tournament', `Envoi du message du tournoi ${tournament.id} impossible:`, error);
    return null;
  });
}

/** Remet le message du tournoi à son état en base. */
async function refreshTournamentMessage(client: Client, tournamentId: string): Promise<void> {
  const loaded = await loadTournament(tournamentId);
  if (!loaded?.tournament.messageId) return;
  const { tournament } = loaded;
  const channel = await fetchGuildChannel(client, tournament.guildId, tournament.channelId);
  if (!channel?.isTextBased()) return;
  const message = await channel.messages.fetch(tournament.messageId!).catch(() => null);
  if (!message) return;
  // `attachments: []` retire l'image précédente, que la nouvelle remplace.
  await message.edit({ ...(await messageFor(loaded, channel)), attachments: [], allowedMentions: { parse: [] } }).catch((error: unknown) => {
    logger.warn('Tournament', `Mise à jour du message du tournoi ${tournament.id} impossible:`, error);
  });
}

/** Accorde l'événement Discord du tournoi à son état en base : créé, déplacé, démarré ou retiré. */
export async function syncTournamentEvent(client: Client, tournamentId: string): Promise<void> {
  const tournament = await prisma.tournament.findUnique({ where: { id: tournamentId } });
  const guild = tournament && client.guilds.cache.get(tournament.guildId);
  if (!tournament || !guild) return;
  const channel = await fetchGuildChannel(client, tournament.guildId, tournament.channelId);
  await syncMirrorEvent(guild, tournament.discordEventId, tournamentMirrorEvent(tournament, channel?.name ?? '', new Date()), async (discordEventId) => {
    const saved = await prisma.tournament.updateMany({
      where: { id: tournamentId, status: tournament.status, discordEventId: tournament.discordEventId },
      data: { discordEventId },
    });
    return saved.count > 0;
  });
}

/** Sans attendre : Discord limite fort les événements, l'action du staff n'a pas à patienter. */
function queueTournamentEventSync(client: Client, tournamentId: string): void {
  syncTournamentEvent(client, tournamentId).catch((error: unknown) => {
    logger.warn('Tournament', `Événement Discord du tournoi ${tournamentId} non mis à jour:`, error);
  });
}

/** Repousse la fin des événements des tournois toujours en cours. Appelé chaque heure. */
export async function extendRunningTournamentEvents(client: Client): Promise<void> {
  const running = await prisma.tournament.findMany({
    // Un tournoi de votes avance tout seul, parfois à trois jours d'intervalle : il n'est jamais oublié.
    where: { status: 'RUNNING', discordEventId: { not: null }, OR: [{ updatedAt: { gte: new Date(Date.now() - EVENT_IDLE_MS) } }, { voteMinutes: { gt: 0 } }] },
    select: { id: true },
  });
  for (const { id } of running) {
    await syncTournamentEvent(client, id).catch((error: unknown) => {
      logger.warn('Tournament', `Événement Discord du tournoi ${id} non prolongé:`, error);
    });
  }
}

/** Regroupe les demandes rapprochées d'un même tournoi en une seule exécution différée. */
function deferred(label: string, task: (client: Client, tournamentId: string) => Promise<void>) {
  const scheduled = new Map<string, NodeJS.Timeout>();
  return (client: Client, tournamentId: string): void => {
    if (scheduled.has(tournamentId)) return;
    const timer = setTimeout(() => {
      scheduled.delete(tournamentId);
      task(client, tournamentId).catch((error: unknown) => {
        logger.warn('Tournament', `${label} du tournoi ${tournamentId} impossible:`, error);
      });
    }, REFRESH_DELAY_MS);
    timer.unref?.();
    scheduled.set(tournamentId, timer);
  };
}

const scheduleTournamentRefresh = deferred('Mise à jour différée', refreshTournamentMessage);
const scheduleVotesSync = deferred('Mise à jour des votes', syncTournamentVotes);

// ── Publication ────────────────────────────────────────────────────────

export type PublishTournamentResult = { ok: true } | { ok: false; reason: 'NOT_DRAFT' | 'NO_CHANNEL' | 'CHANNEL_UNAVAILABLE' };

// ── Inscription par le bouton ──────────────────────────────────────────

/** Membre qui clique ou valide un formulaire, avec ce que l'inscription retient de lui. */
export function applicantOf(interaction: ActionInteraction | ModalSubmitInteraction): Applicant {
  const { member, user } = interaction;
  const name = (member && 'displayName' in member ? member.displayName : null) ?? user.globalName ?? user.username;
  return { userId: user.id, name, roleIds: memberRoleIds(interaction) };
}

export async function handleTourneyInteraction(interaction: ActionInteraction): Promise<void> {
  await interaction.deferReply({ flags: [MessageFlags.Ephemeral] }).catch(() => null);
  const locale = await resolveGuildLocale(interaction.guildId ?? '');
  const reply = (content: string) => interaction.editReply({ content, allowedMentions: { parse: [] } }).catch(() => null);

  const guildId = interaction.guildId;
  if (!guildId || !(await isModuleEnabled(guildId, TOURNAMENTS_MODULE))) {
    await reply(m.tourney_module_off({}, { locale }));
    return;
  }
  const [action, tournamentId, choice] = interaction.customId.slice(TOURNEY_PREFIX.length).split(':');
  if (action === VOTE_ACTION) {
    // Ici, l'identifiant est celui du vote, pas du tournoi.
    await reply(await castTournamentVote(guildId, tournamentId ?? '', Number(choice), interaction.user.id, locale));
    return;
  }
  const tournament = tournamentId ? await prisma.tournament.findFirst({ where: { id: tournamentId, guildId }, select: { id: true, title: true } }) : null;
  if (!tournament) {
    await reply(m.tourney_join_closed({}, { locale }));
    return;
  }

  if (action === MY_MATCH_ACTION) {
    const loaded = await loadTournament(tournament.id, guildId);
    await reply(loaded ? myMatchText(loaded, interaction.user.id, locale) : m.tourney_report_not_running({}, { locale }));
    return;
  }
  if (action === JOIN_ACTION) {
    const result = await joinTournament(tournament.id, guildId, applicantOf(interaction));
    const messages: Record<JoinResult['outcome'], () => string> = {
      joined: () => m.tourney_join_done({ title: tournament.title }, { locale }),
      closed: () => m.tourney_join_closed({}, { locale }),
      already: () => m.tourney_join_already({}, { locale }),
      waiting: () => m.tourney_join_waiting({ position: 'position' in result ? result.position : 0 }, { locale }),
      role: () => m.tourney_join_role({}, { locale }),
    };
    await reply(messages[result.outcome]());
    if (result.outcome === 'joined' || result.outcome === 'waiting') changed(interaction.client, guildId, tournament.id, true);
    return;
  }
  if (action === LEAVE_ACTION) {
    const { outcome, promoted } = await leaveTournament(tournament.id, interaction.user.id);
    const messages = {
      left_waiting: () => m.tourney_leave_waiting({ title: tournament.title }, { locale }),
      left: () => m.tourney_leave_done({ title: tournament.title }, { locale }),
      closed: () => m.tourney_leave_closed({}, { locale }),
      not_in: () => m.tourney_leave_not_in({}, { locale }),
    };
    await reply(messages[outcome]());
    if (outcome === 'left' || outcome === 'left_waiting') changed(interaction.client, guildId, tournament.id, true);
    await notifyPromoted(interaction.client, tournament.id, promoted);
  }
}

/** Prévient les pages ouvertes et remet le message à jour (tout de suite, ou groupé). */
export function changed(client: Client, guildId: string, tournamentId: string, deferred = false): void {
  broadcastDashboardStateChange(guildId, TOURNAMENT_UPDATED);
  if (deferred) {
    scheduleTournamentRefresh(client, tournamentId);
    return;
  }
  refreshTournamentMessage(client, tournamentId).catch((error: unknown) => {
    logger.warn('Tournament', `Mise à jour du tournoi ${tournamentId} impossible:`, error);
  });
}

// ── Participants gérés par le staff ─────────────────────────────────────

// ── Déroulement ────────────────────────────────────────────────────────

/**
 * Un tournoi de votes lancé depuis le brouillon, sans inscriptions (des films, des
 * logos…), n'a pas encore de message : le voici, pour suivre le tableau entre les votes.
 */
async function postTrackingMessage(client: Client, tournamentId: string): Promise<void> {
  const loaded = await loadTournament(tournamentId);
  if (!loaded || loaded.tournament.messageId) return;
  const message = await sendTournamentMessage(client, loaded);
  if (!message) return;
  const saved = await prisma.tournament.updateMany({ where: { id: tournamentId, messageId: null }, data: { messageId: message.id } });
  if (!saved.count) await message.delete().catch(() => null);
}

/**
 * Déroule le tirage au sort en direct dans Discord puis, les noms tous sortis, met le message
 * et les votes au tableau complet. Sans effet si ce tirage se déroule déjà ici.
 */
export function resumeTournamentDraw(client: Client, tournamentId: string): void {
  runTournamentDraw(client, tournamentId)
    .then((guildId) => {
      if (!guildId) return;
      changed(client, guildId, tournamentId);
      scheduleVotesSync(client, tournamentId);
    })
    .catch((error: unknown) => {
      logger.warn('Tournament', `Tirage en direct du tournoi ${tournamentId} interrompu:`, error);
    });
}

/**
 * Tournoi lancé, modifié ou arrêté par le serveur Rust : les pronostics des matchs joués sont
 * tranchés, puis le message, les votes et le tirage en direct rejoignent l'état écrit en base.
 * Sans effet quand tout y est déjà.
 */
export async function followTournamentWrite(client: Client, tournamentId: string, guildId: string): Promise<void> {
  const loaded = await loadTournament(tournamentId, guildId);
  if (!loaded) return;
  await settlePlayedBets(client, loaded).catch((error: unknown) => {
    logger.warn('Tournament', `Pronostics du tournoi ${tournamentId} non tranchés:`, error);
  });

  const { status, voteMinutes, drawStartsAt } = loaded.tournament;
  const isRunning = status === 'RUNNING';
  if (isRunning && voteMinutes) await postTrackingMessage(client, tournamentId);
  if (isRunning && drawStartsAt) resumeTournamentDraw(client, tournamentId);
  scheduleVotesSync(client, tournamentId);
  // Une série de résultats ne réécrit le message qu'une fois.
  if (isRunning) scheduleTournamentRefresh(client, tournamentId);
  else await refreshTournamentMessage(client, tournamentId);
}

/** Un match réglé par forfait n'a été joué par personne : ses mises sont rendues ailleurs. */
async function settlePlayedBets(client: Client, { tournament, board }: LoadedTournament): Promise<void> {
  const open = await prisma.tournamentBet.findMany({ where: { tournamentId: tournament.id, closedAt: null } });
  for (const { phase, stage, round, position } of open) {
    const match = findTournamentMatch(board, phase, stage, round, position);
    const winner = match && !match.forfeit && match.winner !== null ? match.slots[match.winner] : null;
    if (winner) await settleTournamentBet(client, tournament.id, tournament.guildId, { phase, stage, round, position }, winner.id);
  }
}

export type ResultRef = { phase: number; stage: string; round: number; position: number };
/** Ce que publie le premier résultat d'un match, hors identifiants et lien. */
type MatchPlayed = { title: string; matchNumber: number; winnerUserId: string | null; winnerName: string; opponentNames: string[]; score: string };
type FirstResult = { event: MatchPlayed; winnerEntrantId: string };
export type ResultRefusal = TournamentResultError | 'tournament_not_running' | 'tournament_match_not_found' | 'tournament_drawing';

/**
 * Enregistre (input) ou efface (null) le résultat d'un match, puis fait passer le tournoi
 * à terminé ou de nouveau en cours selon le tableau recalculé.
 *
 * `staffId` est null pour un résultat voté. `expected` n'accepte que le match encore à
 * jouer entre ces places : un vote échu n'écrase pas ce que le staff vient de saisir.
 */
export async function setTournamentResult(
  client: Client,
  tournamentId: string,
  guildId: string,
  ref: ResultRef,
  input: { scores?: unknown; places?: unknown } | null,
  staffId: string | null,
  expected?: string[],
): Promise<{ ok: true; board: TournamentBoard } | { ok: false; reason: ResultRefusal }> {
  const written = await prisma.$transaction(async (tx): Promise<{ refusal: ResultRefusal } | { played: FirstResult | null }> => {
    if (!(await lockTournament(tx, tournamentId, ['RUNNING', 'FINISHED']))) return { refusal: 'tournament_not_running' };
    const loaded = await loadTournament(tournamentId, guildId);
    if (!loaded) return { refusal: 'tournament_not_running' };
    if (loaded.draw) return { refusal: 'tournament_drawing' };
    const key = { tournamentId_phase_stage_round_position: { tournamentId, ...ref } };
    const match = findTournamentMatch(loaded.board, ref.phase, ref.stage, ref.round, ref.position);
    const previous = await tx.tournamentResult.findUnique({ where: key });
    const remember = (entrantIds: string[], scores: number[]) =>
      tx.tournamentResultChange.create({
        data: {
          tournamentId,
          guildId,
          ...ref,
          matchNumber: match?.number ?? 0,
          entrantIds,
          scores,
          previousEntrantIds: previous?.entrantIds ?? [],
          previousScores: previous?.scores ?? [],
          changedBy: staffId,
          // Posée ici, sous le verrou : l'ordre des lignes est celui des saisies.
          createdAt: new Date(),
        },
      });

    if (input === null) {
      if (!previous) return { played: null };
      await tx.tournamentResult.delete({ where: key });
      await remember(previous.entrantIds, []);
      return { played: null };
    }
    if (!match) return { refusal: 'tournament_match_not_found' };
    const normalized = normalizeTournamentResult(match, input);
    if ('error' in normalized) return { refusal: normalized.error };
    const entrantIds = match.slots.map((slot) => slot!.id);
    if (expected && (match.status !== 'ready' || expected.join() !== entrantIds.join())) return { refusal: 'tournament_match_not_playable' };
    await tx.tournamentResult.upsert({
      where: key,
      create: { tournamentId, guildId, ...ref, entrantIds, scores: normalized.scores, reportedBy: staffId },
      update: { entrantIds, scores: normalized.scores, reportedBy: staffId },
    });
    // Réenregistrer le même résultat n'est pas une correction.
    if (previous?.scores.join() !== normalized.scores.join() || previous.entrantIds.join() !== entrantIds.join()) await remember(entrantIds, normalized.scores);
    // Seul le premier résultat d'un match compte comme joué : une correction ne redonne rien.
    if (match.status !== 'ready') return { played: null };
    const { winner, score } = tournamentResultOutcome(match.kind, normalized.scores);
    const names = match.slots.map((slot) => slot!.name);
    return {
      played: {
        winnerEntrantId: entrantIds[winner],
        event: {
          title: loaded.tournament.title,
          matchNumber: match.number,
          winnerUserId: entrantContact(loaded.entrants, entrantIds[winner]),
          winnerName: names[winner],
          opponentNames: names.filter((_, i) => i !== winner),
          score,
        },
      },
    };
  });
  if ('refusal' in written) return { ok: false, reason: written.refusal };
  if (written.played) {
    kotboEventBus.publish('tournament:match-played', { guildId, tournamentId, ...written.played.event, url: bracketPublicUrl(guildId, tournamentId), timestamp: Date.now() });
    await settleTournamentBet(client, tournamentId, guildId, ref, written.played.winnerEntrantId).catch((error: unknown) => {
      logger.warn('Tournament', `Pronostics du tournoi ${tournamentId} non tranchés:`, error);
    });
  }

  return { ok: true, board: await settleBoard(client, tournamentId, guildId) };
}

/**
 * Accorde le tournoi à son tableau après un résultat ou un forfait : terminé ou de nouveau en
 * cours, champion annoncé, votes et pronostics sans objet retirés, message remis à jour.
 */
async function settleBoard(client: Client, tournamentId: string, guildId: string): Promise<TournamentBoard> {
  // Le tableau se relit après l'écriture : c'est lui qui dit si le tournoi est fini.
  const loaded = (await loadTournament(tournamentId, guildId))!;
  const status = tournamentStatusAfterResult(loaded.tournament.status, loaded.board.complete);
  if (status !== loaded.tournament.status) {
    await prisma.tournament.updateMany({
      where: { id: tournamentId, status: loaded.tournament.status },
      data: { status, finishedAt: status === 'FINISHED' ? new Date() : null },
    });
    queueTournamentEventSync(client, tournamentId);
  }
  if (status === 'FINISHED') await announceChampion(loaded);
  if (loaded.tournament.voteMinutes) scheduleVotesSync(client, tournamentId);
  await voidForfeitedBets(client, tournamentId, guildId, loaded.board).catch((error: unknown) => {
    logger.warn('Tournament', `Pronostics des matchs forfaits du tournoi ${tournamentId} non remboursés:`, error);
  });
  // Saisie, correction ou effacement, et la fin qui en découle : une série de résultats ne réécrit le message qu'une fois.
  changed(client, guildId, tournamentId, true);
  return loaded.board;
}

/**
 * Publie la fin du tournoi pour un champion pas encore annoncé. Le champ est réservé par
 * une écriture conditionnelle : deux saisies simultanées n'annoncent qu'une fois, et une
 * correction qui garde le même champion n'annonce rien.
 */
async function announceChampion(loaded: LoadedTournament): Promise<void> {
  const { tournament, board, entrants } = loaded;
  const champion = board.champion;
  if (!champion) return;
  const claimed = await prisma.tournament.updateMany({
    where: { id: tournament.id, OR: [{ announcedChampionId: null }, { announcedChampionId: { not: champion.id } }] },
    data: { announcedChampionId: champion.id },
  });
  if (!claimed.count) return;
  kotboEventBus.publish('tournament:finished', {
    guildId: tournament.guildId,
    tournamentId: tournament.id,
    title: tournament.title,
    championUserId: entrantContact(entrants, champion.id),
    championName: champion.name,
    participantCount: entrants.length,
    url: bracketPublicUrl(tournament.guildId, tournament.id),
    timestamp: Date.now(),
  });
}

