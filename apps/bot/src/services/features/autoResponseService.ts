import * as m from '../../lib/paraglide/messages.js';
import { Message, EmbedBuilder, Client, type TextBasedChannel, type ColorResolvable, type GuildMember, type User } from 'discord.js';
import prisma from '../../utils/db.js';
import { logger } from '../../utils/logger.js';
import { cache } from '../../utils/cache.js';
import { neutralizeMassMentions } from '../../utils/mentions.js';
import { firstKillRoleProblem } from './rpg/rpgFirstKillService.js';

import { testSafeRegex } from '../../utils/safeRegex.js';
import { resolveGuildLocale } from '../../utils/i18n.js';
interface WeightedMessage {
  message: string;
  weight: number;
}

function parseWeightedResponses(response: string | null): WeightedMessage[] | null {
  if (!response || !response.trim()) return null;
  try {
    const parsed = JSON.parse(response);
    if (Array.isArray(parsed) && parsed.length > 0 && parsed[0].message !== undefined) {
      return parsed.filter((m) => m.message && m.weight > 0) as WeightedMessage[];
    }
  } catch {}
  return null;
}

function pickWeightedResponse(responses: WeightedMessage[]): string {
  const totalWeight = responses.reduce((sum, r) => sum + r.weight, 0);
  let random = Math.random() * totalWeight;
  for (const r of responses) {
    random -= r.weight;
    if (random <= 0) return r.message;
  }
  return responses[responses.length - 1].message;
}

function resolveResponse(response: string | null): string | null {
  if (!response || !response.trim()) return null;
  const weighted = parseWeightedResponses(response);
  if (weighted && weighted.length > 0) {
    return pickWeightedResponse(weighted);
  }
  return response;
}

/**
 * Remplace les variables (`{user}`, `{username}`, `{server}`, `{channel}`) dans le texte
 * de réponse d'un déclencheur par leurs valeurs réelles pour le contexte donné.
 */
function resolveResponsePlaceholders(
  text: string,
  ctx: { userId: string; member?: GuildMember | null; user?: User | null; guildName?: string | null; channel?: TextBasedChannel | null }
): string {
  if (!text.includes('{')) return text;

  // Pseudo et tag viennent du membre : neutralisés pour qu'un « @everyone »
  // glissé dedans ne notifie pas tout le serveur.
  const username = neutralizeMassMentions(ctx.member?.displayName || ctx.user?.username || 'Utilisateur');
  const tag = neutralizeMassMentions(ctx.user?.username || ctx.member?.user.username || 'inconnu');
  const channelMention = ctx.channel && 'toString' in ctx.channel ? ctx.channel.toString() : '';

  return text
    .replace(/{user}/g, `<@${ctx.userId}>`)
    .replace(/{username}/g, username)
    .replace(/{tag}/g, tag)
    .replace(/{server}/g, ctx.guildName || '')
    .replace(/{channel}/g, channelMention);
}

function buildSendPayload(responseText: string): string | { embeds: EmbedBuilder[] } {
  const isJson = responseText.startsWith('{') && responseText.endsWith('}');
  if (isJson) {
    try {
      const embed = new EmbedBuilder(JSON.parse(responseText));
      return { embeds: [embed] };
    } catch {
      return responseText;
    }
  }
  return responseText;
}

/**
 * Résout le salon de logs du serveur staff lié (si un lien actif existe) pour y relayer une réponse.
 */
async function resolveStaffRelayChannel(client: Client, guildId: string): Promise<TextBasedChannel | null> {
  const staffLink = await prisma.staffServerLink.findFirst({ where: { mainGuildId: guildId, enabled: true } });
  if (!staffLink?.staffLogChannelId) return null;
  const staffGuild = client.guilds.cache.get(staffLink.staffGuildId) || await client.guilds.fetch(staffLink.staffGuildId).catch(() => null);
  const channel = staffGuild?.channels.cache.get(staffLink.staffLogChannelId);
  return channel?.isTextBased() ? (channel as TextBasedChannel) : null;
}

/**
 * Envoie le message de réponse d'un déclencheur vers sa destination configurée
 * (MP, salon du déclencheur, ou salon spécifique), puis relaie sur le serveur staff si demandé.
 */
async function dispatchTriggerResponse(
  client: Client,
  guildId: string,
  item: Pick<AutoResponse, 'responseDestination' | 'responseChannelId' | 'relayToStaffServer'>,
  responseText: string,
  targetUserId: string,
  options: { contextChannel?: TextBasedChannel | null; replyToMessage?: Message | null; member?: GuildMember | null; guildName?: string | null } = {}
) {
  const resolvedText = resolveResponsePlaceholders(responseText, {
    userId: targetUserId,
    member: options.member,
    user: options.member?.user,
    guildName: options.guildName,
    channel: options.contextChannel,
  });
  const payload = buildSendPayload(resolvedText);
  const destination = item.responseDestination || 'DM';

  if (destination === 'CHANNEL' && options.contextChannel?.isSendable()) {
    const channel = options.contextChannel;
    if (options.replyToMessage) {
      await options.replyToMessage.reply(payload).catch(async () => { await channel.send(payload).catch(() => null); });
    } else {
      await channel.send(payload).catch(() => null);
    }
  } else if (destination === 'SPECIFIC_CHANNEL' && item.responseChannelId) {
    const guild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
    const channel = guild?.channels.cache.get(item.responseChannelId);
    if (channel?.isTextBased() && channel.isSendable()) {
      await channel.send(payload).catch(() => null);
    } else {
      const user = await client.users.fetch(targetUserId).catch(() => null);
      await user?.send(payload).catch(() => null);
    }
  } else {
    const user = await client.users.fetch(targetUserId).catch(() => null);
    await user?.send(payload).catch(() => null);
  }

  if (item.relayToStaffServer) {
    const relayChannel = await resolveStaffRelayChannel(client, guildId).catch(() => null);
    if (relayChannel?.isSendable()) await relayChannel.send(payload).catch(() => null);
  }
}

/** JSON libre saisi côté dashboard ou MCP : les champs `unknown` sont vérifiés à l'exécution. */
interface AutoResponseActions {
  sendDm?: unknown;
  timeoutSeconds?: unknown;
  staffAlertChannelId?: unknown;
  staffAlertMessage?: string;
  addXp?: unknown;
  createChannel?: { name?: unknown; type: string; categoryId?: string };
  deleteChannelId?: unknown;
  createRole?: { name?: unknown; color?: ColorResolvable };
  deleteRoleId?: unknown;
  createThread?: unknown;
}

interface AutoResponse {
  id: string;
  guildId: string;
  triggerType: string;
  trigger: string;
  response: string | null;
  matchType: string;
  enabled: boolean;
  roleIdToAdd: string | null;
  roleIdToRemove: string | null;
  deleteTrigger: boolean;
  allowedRoleIds: string[];
  bannedRoleIds: string[];
  allowedChannelIds: string[];
  bannedChannelIds: string[];
  formId: string | null;
  formQuestionLabel: string | null;
  ticketTypeId: string | null;
  ticketQuestionLabel: string | null;
  closeTicket: boolean;
  rejectForm: boolean;
  reactions: string[];
  actions: string | AutoResponseActions | null;
  responseDestination: string | null;
  responseChannelId: string | null;
  relayToStaffServer: boolean;
  cooldownSeconds: number;
  cooldownScope: string;
}

// Cache for triggers: key is guildId, value is list of auto responses
const responsesCache = new Map<string, AutoResponse[]>();

/**
 * Invalide le cache des auto-réponses pour une guilde donnée
 */
/**
 * Donne le rôle d'une réponse automatique, après contrôle à l'exécution : une règle déjà en base
 * (ou écrite par l'agent MCP) ne doit jamais distribuer un rôle Administrateur, @everyone ou
 * géré. Le bot étant l'exécutant, le verrou d'administration ne verrait pas l'ajout.
 */
async function addAutoResponseRole(member: GuildMember, roleId: string): Promise<void> {
  const role = member.guild.roles.cache.get(roleId) ?? await member.guild.roles.fetch(roleId).catch(() => null);
  const problem = firstKillRoleProblem(member.guild, role);
  if (problem) throw new Error(`Rôle refusé pour une réponse automatique : ${problem}`);
  await member.roles.add(roleId);
}

/** Plafond du délai entre deux déclenchements : une semaine. */
export const AUTO_RESPONSE_MAX_COOLDOWN_SECONDS = 7 * 24 * 3600;
/** Compte une utilisation, sans retarder ni faire échouer la réponse. */
function recordAutoResponseUse(id: string): void {
  prisma.autoResponse.updateMany({ where: { id }, data: { usageCount: { increment: 1 }, lastUsedAt: new Date() } })
    .catch((err: unknown) => logger.warn('AutoResponseService', `Utilisation de ${id} non comptée :`, err));
}

export function invalidateAutoResponseCache(guildId: string) {
  responsesCache.delete(guildId);
}

/** Invalide le cache dans chaque shard : l'API (dashboard, MCP) écrit depuis le shard 0, les messages arrivent sur celui du serveur. */
export async function invalidateAutoResponseCacheAcrossShards(client: Client, guildId: string): Promise<void> {
  // Copie lue par le bot Rust, rangée sous le serveur principal du réseau.
  const row = await prisma.autoResponse.findFirst({ where: { guildId }, select: { guildId: true } }).catch(() => null);
  await cache.delete(`guild:${row?.guildId ?? guildId}:auto_responses`);
  if (!client.shard) return invalidateAutoResponseCache(guildId);
  // Le corps est sérialisé puis exécuté dans chaque shard : il recharge ce module par son URL.
  await client.shard.broadcastEval(async (_c, context) => {
    const { invalidateAutoResponseCache } = await import(context.servicePath);
    invalidateAutoResponseCache(context.guildId);
  }, { context: { servicePath: import.meta.url, guildId } }).catch((err: unknown) => {
    logger.error('AutoResponseService', `Invalidation du cache de ${guildId} non propagée à tous les shards :`, err);
  });
}

/**
 * Charge ou récupère depuis le cache les auto-réponses d'une guilde
 */
export async function getAutoResponsesForGuild(guildId: string): Promise<AutoResponse[]> {
  let list = responsesCache.get(guildId);
  if (!list) {
    const dbList = await prisma.autoResponse.findMany({
      where: { guildId, enabled: true },
    });
    list = dbList as unknown as AutoResponse[];
    responsesCache.set(guildId, list);
  }
  return list;
}

/**
 * Exécute les déclencheurs de formulaires
 */
export async function handleFormTrigger(
  guildId: string,
  userId: string,
  formId: string,
  answers: Record<string, string>,
  client: Client
) {
  try {
    const responses = await getAutoResponsesForGuild(guildId);
    const triggers = responses.filter(
      (item) => item.enabled && item.triggerType === 'FORM' && item.formId === formId
    );

    if (triggers.length === 0) return;

    const guild = client.guilds.cache.get(guildId) || await client.guilds.fetch(guildId).catch(() => null);
    if (!guild) return;

    const member = guild.members.cache.get(userId) || await guild.members.fetch(userId).catch(() => null);

    for (const item of triggers) {
      if (!item.formQuestionLabel) continue;

      // Recherche de la réponse de la question par libellé (insensible à la casse)
      const questionKeys = Object.keys(answers);
      const matchedKey = questionKeys.find(
        (k) => k.toLowerCase() === item.formQuestionLabel!.toLowerCase() || answers[k] === item.formQuestionLabel
      );

      if (!matchedKey) continue;
      const answerValue = answers[matchedKey];
      if (!answerValue) continue;

      let isMatch = false;
      const triggerLower = item.trigger.toLowerCase();
      const answerLower = answerValue.toLowerCase();

      if (item.matchType === 'EXACT') {
        isMatch = answerLower === triggerLower;
      } else if (item.matchType === 'CONTAINS') {
        isMatch = answerLower.includes(triggerLower);
      } else if (item.matchType === 'REGEX') {
        try {
          isMatch = testSafeRegex(item.trigger, answerValue);
        } catch (e) {
          logger.warn('AutoResponseService', `Regex invalide pour l'auto-réponse formulaire ${item.id}:`, e);
        }
      }

      if (isMatch) {
        recordAutoResponseUse(item.id);
        // Exécuter les actions
        if (member) {
          if (item.roleIdToAdd) {
            await addAutoResponseRole(member, item.roleIdToAdd).catch((e) => {
              logger.error('AutoResponseService', `Impossible d'ajouter le rôle ${item.roleIdToAdd} au membre ${member.id} via formulaire:`, e);
            });
          }
          if (item.roleIdToRemove) {
            await member.roles.remove(item.roleIdToRemove).catch((e) => {
              logger.error('AutoResponseService', `Impossible de retirer le rôle ${item.roleIdToRemove} du membre ${member.id} via formulaire:`, e);
            });
          }
        }

        // Nouvelle action : Rejeter le formulaire / la candidature
        if (item.rejectForm) {
          const candidature = await prisma.recruitmentCandidature.findFirst({
            where: {
              guildId,
              discordId: userId,
              status: 'PENDING',
              OR: [
                { formId: formId },
                { customFormId: formId }
              ]
            },
            orderBy: { createdAt: 'desc' }
          });

          if (candidature) {
            const rejectMessage = resolveResponse(item.response) || m.x4_autoresponse_auto_reject({}, { locale: await resolveGuildLocale(guildId, guild.preferredLocale) });
            const { rejectCandidature: performReject } = await import('../staff/recruitmentService.js');
            await performReject(
              client,
              guildId,
              candidature.id,
              rejectMessage,
              client.user?.id || 'system'
            ).catch(err => {
              logger.error('AutoResponseService', `Erreur lors du rejet de la candidature ${candidature.id}:`, err);
            });
          }
        } else {
          const resolvedFormResponse = resolveResponse(item.response);
          if (resolvedFormResponse && resolvedFormResponse.trim()) {
            await dispatchTriggerResponse(client, guildId, item, resolvedFormResponse, userId, { member, guildName: guild.name }).catch((e) => {
              logger.error('AutoResponseService', `Impossible d'envoyer la réponse pour trigger de formulaire:`, e);
            });
          }
        }
      }
    }
  } catch (err) {
    logger.error('AutoResponseService', 'Erreur lors du traitement des déclencheurs de formulaires:', err);
  }
}
