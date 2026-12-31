import type { Client } from 'discord.js';
import { broadcastDashboardStateChange } from '../../shared.js';
import { invalidateNicknameModerationCache } from '../../../events/nicknameModeration.js';
import { updateGuildStats } from '../../../events/stats.js';
import { forgetAuditConfig } from '../../../services/analytics/auditDiffService.js';
import { backfillMessageMentions, startWordStatsBackfill } from '../../../services/analytics/wordStatsBackfillService.js';
import { syncMemberClanFromDcLink } from '../../../services/community/clanService.js';
import { tellRustBot } from '../../../services/core/askRustBot.js';
import { scheduleGuildCommandSync } from '../../../services/core/commandDeployment.js';
import { isOwnedByRust } from '../../../services/core/rustOwnership.js';
import { handleFormTrigger, invalidateAutoResponseCacheAcrossShards } from '../../../services/features/autoResponseService.js';
import { addWheelToResults } from '../../../services/features/lotteryService.js';
import { startMessageLoggingBackfill } from '../../../services/features/messageLoggingScraperService.js';
import { notifyStarboardChange, refreshEntry } from '../../../services/features/starboardService.js';
import { followStickyMessage } from '../../../services/features/stickyMessageService.js';
import { followOpenedTicket } from '../../../services/features/ticketService.js';
import { archiveWrittenTranscript } from '../../../services/features/ticketTranscriptStorageService.js';
import { followTournamentWrite } from '../../../services/features/tournaments/tournamentsService.js';
import { refreshDecidedAdminLockRequest } from '../../../services/moderation/adminLockService.js';
import {
  getOrCreateAutoModConfig,
  invalidateAutoModCache,
  syncDiscordAutoModProfileRule,
  syncDiscordAutoModRules,
} from '../../../services/moderation/autoModService.js';
import { invalidateBannedWordsCache } from '../../../services/moderation/bannedWordsService.js';
import { releaseFrozenCaptchas } from '../../../services/moderation/captchaService.js';
import { onLabelsChanged } from '../../../services/moderation/dc/learning.js';
import { invalidateEmojiBans } from '../../../services/moderation/emojiBanService.js';
import { forgetSnipes } from '../../../services/moderation/messageSnipeCache.js';
import { forgetRecentJoins } from '../../../services/moderation/raidProtectionService.js';
import { promoteConfirmedImage } from '../../../services/moderation/scamDatasetService.js';
import { invalidateSpamWeightsCache } from '../../../services/moderation/spam/learning.js';
import { invalidateTagAutomod } from '../../../services/moderation/tagAutomod/tagAutomodService.js';
import { invalidateVisionCache } from '../../../services/moderation/visionService.js';
import { invalidateNetworkScope } from '../../../services/network/networkScope.js';
import { scheduleAutoModulePages } from '../../../services/site/siteAutoService.js';
import { resetCollabRoom } from '../../../services/site/siteCollabService.js';
import { isAllowedLiveChannel, publishGuildSignal } from '../../../services/site/siteLive.js';
import { sendWellbeingAlert } from '../../../services/staff/wellbeingAlerts.js';
import { retireCustomBotIfIneligible } from '../../../services/system/customBotRetire.js';
import { invalidatePlan } from '../../../services/system/planService.js';
import { executeSchedule, reloadScheduleAcrossShards } from '../../../services/system/scheduleService.js';
import prisma from '../../../utils/db.js';
import { logger } from '../../../utils/logger.js';

const DISCORD_ID = /^\d{15,25}$/;
const LOG = 'InternalAPI';

/** Ce que le serveur Rust dit de son écriture, sans garantie de forme. */
type About = Record<string, unknown>;

export function isDiscordId(value: unknown): value is string {
  return typeof value === 'string' && DISCORD_ID.test(value);
}

function text(about: About, name: string): string {
  const value = about[name];
  if (typeof value !== 'string' || !value) throw new Error(`« ${name} » illisible.`);
  return value;
}

function discordId(about: About, name: string): string {
  const value = about[name];
  if (!isDiscordId(value)) throw new Error(`« ${name} » illisible.`);
  return value;
}

/** Ce qui attend Discord ou relit beaucoup de lignes : le serveur Rust n'attend que cinq secondes. */
function inBackground(what: string, guildId: string, work: Promise<unknown>): void {
  work.catch((err) => logger.error(LOG, `${what} impossible pour ${guildId} :`, err));
}

/**
 * Ce que ce processus refait après une écriture du serveur Rust, par nom de
 * donnée : ce que la route du dashboard faisait ici après la même écriture.
 * Porter un module en Rust y ajoute une ligne, pas une route.
 */
export const AFTER_WRITE: Record<string, (client: Client, guildId: string, about: About) => Promise<void>> = {
  banned_words: afterBannedWordsWrite,
  // Décisions du staff sur les doubles comptes : poids et modèles sont réappris.
  detection_decisions: async (_client, guildId) => onLabelsChanged(guildId),
  linked_accounts: afterAccountsLinked,
  emoji_bans: async (_client, guildId) => {
    invalidateEmojiBans(guildId);
    broadcastDashboardStateChange(guildId, 'emoji_bans_updated');
  },
  tag_automod: async (_client, guildId) => {
    invalidateTagAutomod(guildId);
    broadcastDashboardStateChange(guildId, 'tag_automod_updated');
  },
  // Listes et images de Kotbo Vision : le catalogue du serveur est relu.
  vision_catalogue: async (_client, guildId) => invalidateVisionCache(guildId),
  // Un serveur a rejoint ou quitté un réseau : les portées gardées en mémoire sont relues.
  network_scope: async () => invalidateNetworkScope(),
  plan: afterPlanChanged,
  // Déclencheurs d'un serveur : chaque shard relit les siens.
  auto_responses: async (client, guildId) => invalidateAutoResponseCacheAcrossShards(client, guildId),
  form_answered: async (client, guildId, about) => {
    const answers = about.answers && typeof about.answers === 'object' ? (about.answers as Record<string, string>) : {};
    await handleFormTrigger(guildId, discordId(about, 'userId'), text(about, 'formId'), answers, client);
  },
  // Tâche programmée écrite, coupée ou supprimée : `about` porte son `scheduleId`.
  schedule: async (client, _guildId, about) => reloadScheduleAcrossShards(client, text(about, 'scheduleId')),
  // La même, à faire maintenant : elle peut durer, personne ne l'attend.
  schedule_run: async (client, guildId, about) => {
    inBackground('Tâche programmée', guildId, executeSchedule(client, text(about, 'scheduleId')));
  },
  // Message épinglé en bas d'un salon, posté ou retiré : `messageId` vaut null quand il n'y en a plus.
  sticky_message: async (_client, guildId, about) => {
    const { channelId, messageId } = about;
    if (!isDiscordId(channelId) || (messageId !== null && !isDiscordId(messageId))) throw new Error('Message épinglé illisible.');
    await followStickyMessage(guildId, channelId, messageId);
  },
  // Un bloc du site communautaire a changé : ses visiteurs le relisent.
  site: async (_client, guildId, about) => {
    const { channel } = about;
    // `user:<id>` ne part qu'à ce membre : l'abonnement, lui, est contrôlé par le WebSocket.
    const userId = typeof channel === 'string' && channel.startsWith('user:') ? channel.slice(5) : null;
    if (!isAllowedLiveChannel(channel, userId)) throw new Error('Canal du site inconnu.');
    publishGuildSignal(guildId, channel);
  },
  // Une ancienne version redevient le brouillon : les éditeurs connectés repartent d'elle.
  site_page_restored: async (_client, _guildId, about) => resetCollabRoom(text(about, 'pageId')),
  // Un message banni du starboard y est de nouveau admis : ses votes sont recomptés.
  starboard_entry: async (client, guildId, about) => {
    await refreshEntry(client, guildId, discordId(about, 'channelId'), discordId(about, 'messageId'));
    notifyStarboardChange(guildId);
  },
  // Résultats publiés sans leur roue, que seul ce processus sait dessiner.
  lottery_wheel: async (client, guildId, about) => {
    const [lotteryId, channelId, messageId] = [text(about, 'lotteryId'), discordId(about, 'channelId'), discordId(about, 'messageId')];
    inBackground('Roue de la loterie', guildId, addWheelToResults(client, guildId, lotteryId, channelId, messageId));
  },
  // Des salons compteurs viennent d'être créés : ils portent encore leur nom de départ.
  server_counters: async (client, guildId) => {
    inBackground('Compteurs du serveur', guildId, updateGuildStats(client, guildId));
  },
  tournament: async (client, guildId, about) => {
    inBackground('Suivi du tournoi', guildId, followTournamentWrite(client, text(about, 'tournamentId'), guildId));
  },
  ticket_transcript: async (_client, guildId, about) => {
    inBackground('Copie de la transcription', guildId, archiveWrittenTranscript(guildId, text(about, 'ticketId'), text(about, 'transcriptId')));
  },
  // Les questions attendent les réponses du membre, jusqu'à cinq minutes chacune.
  ticket_opened: async (client, guildId, about) => {
    inBackground('Ouverture du ticket', guildId, followOpenedTicket(client, guildId, text(about, 'ticketId'), about.asksQuestions === true));
  },
  modules_switched: async (client, guildId, about) => {
    scheduleGuildCommandSync(client, guildId);
    if (about.turnedOn === true) scheduleAutoModulePages(client, guildId);
  },
  wellbeing_dissolution: afterDissolutionAsked,
  admin_lock: async (client, guildId, about) => refreshDecidedAdminLockRequest(client, guildId, text(about, 'requestId')),
  nickname_moderation: async (client, guildId) => {
    invalidateNicknameModerationCache(guildId);
    if (isOwnedByRust('automod')) return;
    inBackground('Synchronisation AutoMod Pseudos', guildId, syncDiscordAutoModProfileRule(client, guildId));
  },
  // Coupe-circuit du verrou d'administration : ce processus tient ses réglages en mémoire.
  admin_lock_settings: async (_client, guildId) => invalidateAutoModCache(guildId),
  native_automod: async (client, guildId) => {
    invalidateAutoModCache(guildId);
    // Le module repris, le serveur Rust demande la copie au bot Rust.
    if (isOwnedByRust('automod')) return;
    inBackground('Synchronisation AutoMod', guildId, writeNativeAutoMod(client, guildId));
  },
  // Quels changements du serveur sont gardés : ce processus tient ces réglages en mémoire.
  kept_changes: async (_client, guildId) => forgetAuditConfig(guildId),
  message_recording: async (client, guildId, about) => {
    if (about.forgetsDeleted === true) {
      forgetSnipes(guildId);
      if (isOwnedByRust('sanctions')) tellRustBot('sanctions', 'deleted_messages_forgotten', guildId);
    }
    if (about.startsReading === true) inBackground('Lecture des messages', guildId, startMessageLoggingBackfill(client, guildId));
  },
  word_statistics: async (_client, guildId) => {
    inBackground('Statistiques de mots', guildId, readKeptWords(guildId));
  },
  raid_mode: async (_client, guildId) => {
    if (isOwnedByRust('raid_protection')) return tellRustBot('raid_protection', 'raid_mode_over', guildId);
    forgetRecentJoins(guildId);
  },
  held_newcomers: async (client, guildId) => {
    if (isOwnedByRust('raid_protection')) return tellRustBot('raid_protection', 'held_newcomers', guildId);
    const guild = client.guilds.cache.get(guildId) ?? (await client.guilds.fetch(guildId));
    inBackground('Captchas retenus', guildId, releaseFrozenCaptchas(guild));
  },
  spam_weights: async (_client, guildId) => invalidateSpamWeightsCache(guildId),
  // Image jugée par le staff : `confirmedHash` vaut null quand elle ne se partage pas.
  vision_review: async (_client, guildId, about) => {
    invalidateVisionCache(guildId);
    const { confirmedHash, fingerprint } = about;
    if (typeof confirmedHash !== 'string') return;
    await promoteConfirmedImage(guildId, confirmedHash, typeof fingerprint === 'string' ? fingerprint : null);
  },
};

/** La fin de la cellule de suivi est demandée : ses membres sont prévenus. */
async function afterDissolutionAsked(client: Client, guildId: string, about: About): Promise<void> {
  const expiresAt = new Date(text(about, 'expiresAt'));
  if (about.stage !== 'dissolution_requested' || Number.isNaN(expiresAt.getTime())) throw new Error('Dissolution illisible.');
  const cell = await prisma.wellbeingConfig.findUnique({ where: { guildId } });
  if (!cell) return;
  await sendWellbeingAlert(client, guildId, cell, 'DISSOLUTION', { actorId: text(about, 'actorId'), stage: about.stage, expiresAt }, cell.teamUserIds);
}

async function writeNativeAutoMod(client: Client, guildId: string): Promise<void> {
  await syncDiscordAutoModRules(client, guildId, await getOrCreateAutoModConfig(guildId));
  await syncDiscordAutoModProfileRule(client, guildId);
}

/** Les messages déjà gardés entrent dans les statistiques, mentions comprises. */
async function readKeptWords(guildId: string): Promise<void> {
  if (isOwnedByRust('analytics')) return tellRustBot('analytics', 'word_stats_turned_on', guildId);
  await backfillMessageMentions(guildId).catch((err) => logger.error(LOG, `Mentions des messages de ${guildId} non relues :`, err));
  await startWordStatsBackfill(guildId);
}

/** L'offre d'un serveur a changé : modules et commandes suivent, le bot perso s'arrête s'il n'est plus compris. */
async function afterPlanChanged(_client: Client, guildId: string): Promise<void> {
  await invalidatePlan(guildId);
  await retireCustomBotIfIneligible(guildId);
}

/** Deux comptes reliés partagent le même clan : seul ce processus touche aux rôles Discord. */
async function afterAccountsLinked(_client: Client, guildId: string, about: About): Promise<void> {
  const { user1Id, user2Id } = about;
  if (!isDiscordId(user1Id) || !isDiscordId(user2Id)) throw new Error('Comptes liés illisibles.');
  await syncMemberClanFromDcLink(guildId, user1Id, user2Id);
}

/** La liste gardée en mémoire est relue, les pages ouvertes prévenues, AutoMod recopié. */
async function afterBannedWordsWrite(client: Client, guildId: string): Promise<void> {
  invalidateBannedWordsCache(guildId);
  broadcastDashboardStateChange(guildId, 'banned_words_updated');
  if (isOwnedByRust('automod')) return;
  const guild = await prisma.guild.findUnique({
    where: { id: guildId },
    select: { nickModDiscordAutoModSync: true },
  });
  if (!guild?.nickModDiscordAutoModSync) return;
  inBackground('Synchronisation AutoMod Pseudos', guildId, syncDiscordAutoModProfileRule(client, guildId));
}
