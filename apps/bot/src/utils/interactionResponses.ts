import {
  BaseInteraction,
  MessageFlags,
  type InteractionReplyOptions,
} from 'discord.js';
import { supportRow } from './supportButton.js';

type RepliableInteractionLike = {
  deferred?: boolean;
  replied?: boolean;
  isRepliable: () => boolean;
  followUp: (options: InteractionReplyOptions) => Promise<unknown>;
  reply: (options: InteractionReplyOptions) => Promise<unknown>;
};

export async function replyOrFollowUp(
  interaction: RepliableInteractionLike,
  payload: InteractionReplyOptions,
): Promise<void> {
  if (!interaction.isRepliable()) return;

  if (interaction.deferred || interaction.replied) {
    await interaction.followUp(payload);
    return;
  }

  await interaction.reply(payload);
}

/**
 * Prévient le membre qu'une interaction a échoué ; `false` si elle a déjà sa
 * réponse. Différée, elle l'attend encore : le followUp remplace « Kotbo
 * réfléchit… » après un deferReply et s'ajoute en éphémère après un deferUpdate.
 */
export async function notifyInteractionFailure(interaction: BaseInteraction, content: string): Promise<boolean> {
  if (!interaction.isRepliable() || interaction.replied) return false;
  await replyOrFollowUp(interaction, { content, components: [supportRow(interaction.locale)], flags: [MessageFlags.Ephemeral] });
  return true;
}
