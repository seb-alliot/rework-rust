import {
  ActionRowBuilder,
  ButtonBuilder,
  ContainerBuilder,
  EmbedBuilder,
  MessageFlags,
  SeparatorBuilder,
  SeparatorSpacingSize,
  StringSelectMenuBuilder,
  TextDisplayBuilder,
  type ButtonInteraction,
  type MessageActionRowComponentBuilder,
  type ModalSubmitInteraction,
  type StringSelectMenuInteraction,
  type UserSelectMenuInteraction,
} from 'discord.js';
import { logger } from '../../utils/logger.js';
import { errorEmbed, truncate } from '../../utils/embeds.js';
import { type BotLocale } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';
import { embedToV2 } from '../../utils/patchV2.js';
import { icon, RPG_COLORS } from './rpg/rpgIcons.js';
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

interface LocalRpgItem {
  id: string;
  name: string;
  description: string;
  emoji: string;
  type: string;
  rarity: string;
  levelRequired: number;
  atkBonus: number;
  defBonus: number;
  spdBonus: number;
  hpBonus: number;
  hpRestore: number;
  energyRestore: number;
  levelXpReward: number;
  clanPointsReward: number;
  raidAssaultBonus: number;
  price: number;
}

// ─────────────────────────────────────────────────────────────
// Helpers
// ─────────────────────────────────────────────────────────────

// Les barres de progression vivent désormais dans `rpgIcons` : elles sont faites
// des segments du module, et non plus de carrés Unicode répétés.

export async function ensureOwner(interaction: PanelInteraction, ownerId: string, locale: Locale): Promise<boolean> {
  if (interaction.user.id === ownerId) return true;
  await interaction.reply({ content: m.rpg_hub_not_yours({}, { locale }), flags: [MessageFlags.Ephemeral] });
  return false;
}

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

/**
 * Pose un retour d'action sur une vue, quelle que soit sa forme.
 *
 * Les écrans en conteneur V2 n'ont pas d'embed : écrire dans `view.embeds[0]` y plantait.
 * Le retour y devient une dernière ligne en petit, à l'endroit où l'oeil cherche le pied
 * de page d'un embed.
 */
export function withNote(view: PanelView, text: string): PanelView {
  if (!text) return view;

  if (view.container) {
    view.container.addTextDisplayComponents(new TextDisplayBuilder().setContent(`-# ${truncate(text, 400)}`));
    return view;
  }

  view.embeds[0]?.setFooter({ text: truncate(text, 2048) });
  return view;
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

// ─────────────────────────────────────────────────────────────
// Inventaire
// ─────────────────────────────────────────────────────────────

export type BagCategory = 'all' | 'WEAPON' | 'ARMOR' | 'ACCESSORY' | 'POTION' | 'SCROLL' | 'MATERIAL';

export const BAG_CATEGORIES: BagCategory[] = ['all', 'WEAPON', 'ARMOR', 'ACCESSORY', 'POTION', 'SCROLL', 'MATERIAL'];

export function bagCategoryLabel(category: BagCategory, locale: Locale): string {
  if (category === 'all') return m.rpg_inventory_cat_all({}, { locale });
  return shopCategoryLabel(category, locale);
}

/** Bonus d'un objet, en une ligne. Vide quand l'objet n'en porte aucun. */
export function itemStatLine(item: LocalRpgItem, locale: Locale): string {
  const parts = [
    item.atkBonus ? `${icon('rpgAtk')} +${item.atkBonus}` : null,
    item.defBonus ? `${icon('rpgDef')} +${item.defBonus}` : null,
    item.spdBonus ? `${icon('rpgSpd')} +${item.spdBonus}` : null,
    item.hpBonus ? `${icon('rpgHp')} +${item.hpBonus}` : null,
    item.hpRestore ? `${icon('rpgHp')} ${m.rpg_item_restores_hp({ hp: item.hpRestore }, { locale })}` : null,
    item.energyRestore ? `${icon('rpgEnergy')} +${item.energyRestore}` : null,
  ].filter((part): part is string => part !== null);

  return parts.join('  ');
}

// ─────────────────────────────────────────────────────────────
// Boutique
// ─────────────────────────────────────────────────────────────

/**
 * Discord valide chaque option de menu et agrège ses refus en une seule erreur opaque
 * (« Received one or more errors ») qui ne nomme pas l'option fautive. Une description vide
 * ou un emoji qui n'en est pas un suffit : un objet créé au dashboard sans description, ou
 * dont le champ emoji contient du texte, rendait toute la boutique inaccessible.
 */
export function optionDescription(value: string | null | undefined): string | undefined {
  const text = value?.trim();
  return text ? truncate(text, 100) : undefined;
}

/** Emoji unicode, ou emoji personnalisé `<a?:nom:id>`. Tout le reste est écarté. */
export function optionEmoji(value: string | null | undefined): string | undefined {
  const text = value?.trim();
  if (!text) return undefined;
  if (/^<a?:\w{2,32}:\d{17,20}>$/.test(text)) return text;
  return /\p{Extended_Pictographic}/u.test(text) ? text : undefined;
}

export function shopCategoryLabel(type: string, locale: Locale): string {
  switch (type) {
    case 'WEAPON': return m.rpg_shop_type_weapon({}, { locale });
    case 'ARMOR': return m.rpg_shop_type_armor({}, { locale });
    case 'ACCESSORY': return m.rpg_shop_type_accessory({}, { locale });
    case 'POTION': return m.rpg_shop_type_potion({}, { locale });
    case 'MATERIAL': return m.rpg_shop_type_material({}, { locale });
    case 'SCROLL': return m.rpg_shop_type_scroll({}, { locale });
    case 'QUEST': return m.rpg_shop_type_quest({}, { locale });
    default: return type;
  }
}
