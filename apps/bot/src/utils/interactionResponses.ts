import {
  BaseInteraction,
  MessageFlags,
  type InteractionEditReplyOptions,
  type InteractionReplyOptions,
  type InteractionUpdateOptions,
  type MessageCreateOptions,
  type TextChannel,
} from 'discord.js';
import { supportRow } from './supportButton.js';

type RepliableInteractionLike = {
  deferred?: boolean;
  replied?: boolean;
  isRepliable: () => boolean;
  followUp: (options: InteractionReplyOptions) => Promise<unknown>;
  reply: (options: InteractionReplyOptions) => Promise<unknown>;
};

function canUpdateInteraction(value: unknown): value is { update: (options: InteractionUpdateOptions) => Promise<unknown> } {
  if (!value || typeof value !== 'object') return false;
  const candidate = value as { update?: unknown };
  return typeof candidate.update === 'function';
}

function toEditReplyOptions(payload: InteractionReplyOptions): InteractionEditReplyOptions {
  return {
    content: payload.content,
    embeds: payload.embeds,
    components: payload.components,
    files: payload.files,
    allowedMentions: payload.allowedMentions,
    flags: payload.flags as InteractionEditReplyOptions['flags'],
  };
}

function toUpdateOptions(payload: InteractionReplyOptions): InteractionUpdateOptions {
  return {
    content: payload.content,
    embeds: payload.embeds,
    components: payload.components,
    files: payload.files,
    allowedMentions: payload.allowedMentions,
    flags: payload.flags as InteractionUpdateOptions['flags'],
  };
}

function toChannelMessageOptions(payload: InteractionReplyOptions): MessageCreateOptions {
  return {
    content: payload.content,
    embeds: payload.embeds,
    components: payload.components,
    files: payload.files,
    allowedMentions: payload.allowedMentions,
    flags: payload.flags as MessageCreateOptions['flags'],
  };
}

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

export async function acknowledgeInteraction(
  interaction: BaseInteraction,
  flags: InteractionReplyOptions['flags'] = [MessageFlags.Ephemeral],
): Promise<void> {
  if (!interaction.isRepliable() || interaction.deferred || interaction.replied) return;

  const candidate = interaction as unknown as { deferUpdate?: () => Promise<void>; deferReply?: (options: InteractionReplyOptions) => Promise<void> };

  if (typeof candidate.deferUpdate === 'function' && interaction.isMessageComponent()) {
    await candidate.deferUpdate();
    return;
  }

  if (typeof candidate.deferReply === 'function') {
    await candidate.deferReply({ flags });
  }
}

export async function renderPanelTarget(
  target: TextChannel | BaseInteraction,
  payload: InteractionReplyOptions,
): Promise<void> {
  if (!(target instanceof BaseInteraction)) {
    await target.send(toChannelMessageOptions(payload));
    return;
  }

  if (!target.isRepliable()) return;

  if (target.deferred || target.replied) {
    await target.editReply(toEditReplyOptions(payload));
    return;
  }

  if (target.isMessageComponent()) {
    await target.update(toUpdateOptions(payload));
    return;
  }

  if (target.isModalSubmit() && canUpdateInteraction(target)) {
    await target.update(toUpdateOptions(payload));
    return;
  }

  await target.reply({
    ...payload,
    flags: payload.flags ?? [MessageFlags.Ephemeral],
  });
}
