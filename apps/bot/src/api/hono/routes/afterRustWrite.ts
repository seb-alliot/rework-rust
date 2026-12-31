import type { Client } from 'discord.js';
import { broadcastDashboardStateChange } from '../../shared.js';
import { invalidateNicknameModerationCache } from '../../../events/nicknameModeration.js';
import { syncMemberClanFromDcLink } from '../../../services/community/clanService.js';
import { tellRustBot } from '../../../services/core/askRustBot.js';
import { scheduleGuildCommandSync } from '../../../services/core/commandDeployment.js';
import { handleFormTrigger, invalidateAutoResponseCacheAcrossShards } from '../../../services/features/autoResponseService.js';
import { addWheelToResults } from '../../../services/features/lotteryService.js';
import { startMessageLoggingBackfill } from '../../../services/features/messageLoggingScraperService.js';
import { followTournamentWrite } from '../../../services/features/tournaments/tournamentsService.js';
import { refreshDecidedAdminLockRequest } from '../../../services/moderation/adminLockService.js';
import { invalidateAutoModCache } from '../../../services/moderation/autoModService.js';
import { invalidateBannedWordsCache } from '../../../services/moderation/bannedWordsService.js';
import { onLabelsChanged } from '../../../services/moderation/dc/learning.js';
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
  // Résultats publiés sans leur roue, que seul ce processus sait dessiner.
  lottery_wheel: async (client, guildId, about) => {
    const [lotteryId, channelId, messageId] = [text(about, 'lotteryId'), discordId(about, 'channelId'), discordId(about, 'messageId')];
    inBackground('Roue de la loterie', guildId, addWheelToResults(client, guildId, lotteryId, channelId, messageId));
  },
  // Des salons compteurs viennent d'être créés : ils portent encore leur nom de départ.
  server_counters: async (_client, guildId) => tellRustBot('analytics', 'stat_channels_rename', guildId),
  tournament: async (client, guildId, about) => {
    inBackground('Suivi du tournoi', guildId, followTournamentWrite(client, text(about, 'tournamentId'), guildId));
  },
  modules_switched: async (client, guildId, about) => {
    scheduleGuildCommandSync(client, guildId);
    if (about.turnedOn === true) scheduleAutoModulePages(client, guildId);
  },
  wellbeing_dissolution: afterDissolutionAsked,
  admin_lock: async (client, guildId, about) => refreshDecidedAdminLockRequest(client, guildId, text(about, 'requestId')),
  nickname_moderation: async (_client, guildId) => invalidateNicknameModerationCache(guildId),
  // Coupe-circuit du verrou d'administration : ce processus tient ses réglages en mémoire.
  admin_lock_settings: async (_client, guildId) => invalidateAutoModCache(guildId),
  // La copie chez Discord est demandée au bot Rust par le serveur Rust.
  native_automod: async (_client, guildId) => invalidateAutoModCache(guildId),
  message_recording: async (client, guildId, about) => {
    if (about.forgetsDeleted === true) {
      tellRustBot('sanctions', 'deleted_messages_forgotten', guildId);
    }
    if (about.startsReading === true) inBackground('Lecture des messages', guildId, startMessageLoggingBackfill(client, guildId));
  },
  raid_mode: async (_client, guildId) => tellRustBot('raid_protection', 'raid_mode_over', guildId),
  held_newcomers: async (_client, guildId) => tellRustBot('raid_protection', 'held_newcomers', guildId),
  // Image jugée ou apprise par le serveur Rust, qui la partage lui-même.
  vision_review: async (_client, guildId) => invalidateVisionCache(guildId),
};

/** La fin de la cellule de suivi est demandée : ses membres sont prévenus. */
async function afterDissolutionAsked(client: Client, guildId: string, about: About): Promise<void> {
  const expiresAt = new Date(text(about, 'expiresAt'));
  if (about.stage !== 'dissolution_requested' || Number.isNaN(expiresAt.getTime())) throw new Error('Dissolution illisible.');
  const cell = await prisma.wellbeingConfig.findUnique({ where: { guildId } });
  if (!cell) return;
  await sendWellbeingAlert(client, guildId, cell, 'DISSOLUTION', { actorId: text(about, 'actorId'), stage: about.stage, expiresAt }, cell.teamUserIds);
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
}
