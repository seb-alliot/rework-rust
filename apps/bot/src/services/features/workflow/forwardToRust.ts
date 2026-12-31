/**
 * Événements métier des automatisations, confiés au bot Rust quand il a repris le module.
 *
 * Ce sont ceux que Discord n'envoie pas : ils naissent ici, ou arrivent du dashboard par
 * `/api/internal/events/announce`, et n'ont que ce chemin. Ceux de Discord restent dans
 * `workflow.module.ts` et ne sont jamais confiés : le bot Rust les entend lui-même, ils
 * partiraient deux fois.
 */
import { randomUUID } from 'node:crypto';
import type { Client } from 'discord.js';
import { currentCascadeDepth, kotboEventBus, type KotboEventName } from '@kotbo/core';
import { tellRustBotEvent } from '../../core/askRustBot.js';
import { isModuleEnabled } from '../../core/moduleGate.js';
import { activeTriggerEvents, dispatchEvent } from './workflowService.js';

// Un module éteint ne publie rien : aucune de ces lignes n'a à le vérifier. `fun:game-won` ne
// vient que des salons fun actifs, `suggestion:threshold-reached` part une fois par suggestion.
const BUSINESS_EVENTS = [
  'member:tag', 'member:join:invite', 'member:birthday', 'member:messages-counted', 'member:voice-counted',
  'level:up', 'quest:completed', 'season:started', 'season:ended', 'reputation:given',
  'verification:passed', 'automod:triggered', 'aegis:alert', 'sanction:applied',
  'ban-appeal:submitted', 'ban-appeal:decided',
  'ticket:created', 'ticket:message', 'ticket:claimed', 'ticket:unclaimed', 'ticket:closed', 'ticket:reopened', 'ticket:rated',
  'rpg:raid-rewarded', 'rpg:dungeon-cleared', 'rpg:fish-caught', 'rpg:tower-climbed', 'rpg:campaign-chapter',
  'rpg:guild-building', 'rpg:arena-duel',
  'counting:counted', 'counting:broken', 'fun:game-won', 'confession:posted', 'tempvoice:created', 'drop:claimed',
  'giveaway:entry', 'giveaway:winner', 'giveaway:ended', 'lottery:tickets-bought', 'lottery:winner',
  'bet:resolved', 'bet:refunded', 'clan:debt-opened', 'clan:debt-cleared', 'shop:order-completed', 'shop:order-refused',
  'starboard:featured', 'starboard:removed', 'form:submitted',
  'suggestion:created', 'suggestion:resolved', 'suggestion:threshold-reached',
  'tournament:started', 'tournament:match-played', 'tournament:finished', 'event:registered', 'event:published',
  'twitch:live-started', 'twitch:live-ended', 'channel:health-alert',
  'recruitment:hired', 'recruitment:rejected', 'absence:approved', 'absence:ended', 'staff:task-completed',
] as const satisfies readonly KotboEventName[];

export function forwardBusinessEvents(client: Client, busModuleName: string): void {
  for (const event of BUSINESS_EVENTS) {
    kotboEventBus.subscribe(event, async (payload) => {
      if ('isBot' in payload && payload.isBot) return;
      await handOver(client, event, payload as unknown as Record<string, unknown> & { guildId: string });
    }, busModuleName);
  }
}

/** Un seul des deux bots lance les automatisations de l'événement. */
async function handOver(
  client: Client,
  event: string,
  payload: Record<string, unknown> & { guildId: string },
): Promise<void> {
  const { guildId } = payload;
  if (!(await isModuleEnabled(guildId, 'workflows'))) return;
  // En mode distribué, tous les processus reçoivent l'événement : celui qui voit le serveur agit.
  if (!client.guilds.cache.has(guildId)) return;
  if (!(await activeTriggerEvents(guildId)).includes(event)) return;

  // `id` : le bot Rust ne prend qu'une fois chaque événement.
  const told = { id: randomUUID(), event, payload, cascade: currentCascadeDepth() };
  if (await tellRustBotEvent('workflows', 'workflow_event', guildId, told)) return;
  await dispatchEvent(client, guildId, event, payload);
}
