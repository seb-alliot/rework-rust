import {
  ActionRowBuilder,
  ButtonBuilder,
  ContainerBuilder,
  EmbedBuilder,
  MessageFlags,
  SeparatorBuilder,
  SeparatorSpacingSize,
  StringSelectMenuBuilder,
  type ButtonInteraction,
  type MessageActionRowComponentBuilder,
  type ModalSubmitInteraction,
  type StringSelectMenuInteraction,
  type UserSelectMenuInteraction,
} from 'discord.js';
import { logger } from '../../utils/logger.js';
import { errorEmbed } from '../../utils/embeds.js';
import { type BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';
import { embedToV2 } from '../../utils/patchV2.js';
import { RPG_COLORS } from './rpg/rpgIcons.js';
import { localizedErrorMessage } from '../../utils/publicError.js';

export type Locale = BotLocale;
export type PanelInteraction = ButtonInteraction | StringSelectMenuInteraction | UserSelectMenuInteraction | ModalSubmitInteraction;

export type PanelRow = ActionRowBuilder<ButtonBuilder | StringSelectMenuBuilder>;

/**
 * Un écran du hub.
 *
 * `embeds` reste la façon normale de décrire un écran : le rendu les convertit
 * en Components V2 au dernier moment, ce qui laisse les gestionnaires poser un
 * pied de page sur `view.embeds[0]` après coup, comme avant. `container` sert
 * aux écrans qui ont besoin de composants riches - la boutique et son bouton
 * par article - que jamais un embed ne saura porter.
 */
export type PanelView = {
  embeds: EmbedBuilder[];
  components: PanelRow[];
  container?: ContainerBuilder;
  /**
   * Pièces jointes de l'écran, référencées par `attachment://` dans un embed.
   *
   * Un écran sans image doit poser un tableau VIDE et non l'omettre : sur une mise à
   * jour de message, Discord conserve les pièces jointes précédentes tant qu'on ne lui
   * dit pas le contraire, et la carte d'un écran resterait collée au suivant.
   */
  files?: { attachment: Buffer; name: string }[];
};

/** Charge utile prête à envoyer : un ou plusieurs conteneurs, et leurs pièces jointes. */
type PanelPayload = {
  components: ContainerBuilder[];
  flags: MessageFlags.IsComponentsV2;
  allowedMentions: { parse: [] };
  files: { attachment: Buffer; name: string }[];
};

// ─────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────

// Les barres de progression vivent désormais dans `rpgIcons` : elles sont faites
// des segments du module, et non plus de carrés Unicode répétés.

export async function replyPanelError(interaction: PanelInteraction, err: unknown, locale: Locale): Promise<void> {
  const embed = errorEmbed(m.rpg_generic_error_title({}, { locale }), localizedErrorMessage(err, locale, m.rpg_generic_error_desc({}, { locale })));

  // Les écrans qui défèrent l'interaction (combat, boss) ne peuvent plus utiliser `reply` :
  // l'appel échouait alors en silence et le joueur ne voyait jamais l'erreur.
  if (interaction.deferred || interaction.replied) {
    await interaction.followUp({ embeds: [embed], flags: [MessageFlags.Ephemeral] }).catch(() => null);
    return;
  }

  await interaction.reply({ embeds: [embed], flags: [MessageFlags.Ephemeral] }).catch(() => null);
}

/**
 * Compose l'écran en un seul bloc Components V2, commandes comprises.
 *
 * Les rangées vivaient sous l'embed, dans un bloc séparé : à chaque changement
 * d'écran, le corps et les boutons se redessinaient l'un après l'autre et la
 * navigation sautait. Enfermer les commandes dans le conteneur de l'écran -
 * comme le fait `/casier` - donne une carte unique qui se remplace d'un bloc.
 *
 * Le nombre de composants ne change pas : ils sont seulement imbriqués, ce qui
 * laisse intacte la limite des 40 par message.
 */
/**
 * Nombre de composants d'un conteneur, enfants compris.
 *
 * Discord plafonne un message à `MAX_MESSAGE_COMPONENTS`, en comptant TOUT : le
 * conteneur, chaque bloc de texte, chaque séparateur, et surtout chaque section, qui
 * en vaut trois à elle seule. Au-delà, il rejette le message entier avec un
 * `COMPONENT_MAX_TOTAL_COMPONENTS_EXCEEDED` qui ne dit pas quel écran est en cause.
 */
export function countComponents(node: unknown): number {
  if (Array.isArray(node)) {
    return node.reduce<number>((total, child) => total + countComponents(child), 0);
  }
  if (!node || typeof node !== 'object') return 0;

  const record = node as Record<string, unknown>;
  // Un nœud sans `type` est un emballage (accessoire, média) : il ne compte pas pour
  // lui-même, seulement pour ce qu'il contient.
  const self = typeof record.type === 'number' ? 1 : 0;

  return self
    + countComponents(record.components)
    + countComponents(record.accessory)
    + countComponents(record.items);
}

/** Plafond de composants d'un message, imposé par Discord. */
export const MAX_MESSAGE_COMPONENTS = 40;

export function renderPanelView(view: PanelView): PanelPayload {
  const containers = view.container
    ? [view.container]
    : view.embeds.map((embed) => embedToV2(embed));

  if (containers.length === 0) {
    containers.push(new ContainerBuilder().setAccentColor(RPG_COLORS.hub));
  }

  const host = containers[containers.length - 1];
  if (view.components.length > 0) {
    host.addSeparatorComponents(new SeparatorBuilder().setDivider(true).setSpacing(SeparatorSpacingSize.Small));
    for (const row of view.components) {
      host.addActionRowComponents(row as ActionRowBuilder<MessageActionRowComponentBuilder>);
    }
  }

  // Un dépassement rend le message inaffichable : mieux vaut le nommer ici, avec ce
  // qu'il contient, que de lire un code d'erreur nu dans les journaux de Discord.
  const used = countComponents(containers.map((entry) => entry.toJSON()));
  if (used > MAX_MESSAGE_COMPONENTS) {
    logger.error('RpgPanel', `Écran à ${used} composants, au-delà des ${MAX_MESSAGE_COMPONENTS} autorisés : Discord le refusera.`);
  }

  return {
    components: containers,
    flags: MessageFlags.IsComponentsV2,
    // Les fiches de guilde et les tableaux de guerre citent des membres : un
    // embed n'a jamais notifié, un TextDisplay le ferait sans ce garde-fou.
    allowedMentions: { parse: [] },
    // Toujours transmis, même vide : une mise à jour de message qui n'énumère pas ses
    // pièces jointes garde celles d'avant, et la carte d'un écran resterait affichée
    // sur le suivant.
    files: view.files ?? [],
  };
}

export async function respond(interaction: PanelInteraction, view: PanelView): Promise<void> {
  const payload = renderPanelView(view);

  if (interaction.deferred) {
    await interaction.editReply(payload);
    return;
  }

  if (interaction.isModalSubmit() && interaction.isFromMessage()) {
    await interaction.update(payload);
    return;
  }
  if (interaction.isButton() || interaction.isStringSelectMenu()) {
    await interaction.update(payload);
    return;
  }
  await interaction.reply(payload);
}
