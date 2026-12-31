import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, type SharedNameAndDescription } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';

// Noms et descriptions localises par Discord selon le client de chaque membre.
// Le code lit les options par leur nom par defaut, celui de `meta.name`.
const meta = getCommandMetadata('gvw_cmd');
const startMeta = getCommandMetadata('gvw_sub_start');
const endMeta = getCommandMetadata('gvw_sub_end');
const rerollMeta = getCommandMetadata('gvw_sub_reroll');
const prizeMeta = getCommandMetadata('gvw_opt_prize');
const winnersMeta = getCommandMetadata('gvw_opt_winners');
const durationMeta = getCommandMetadata('gvw_opt_duration');
const templateMeta = getCommandMetadata('gvw_opt_template');
const descriptionMeta = getCommandMetadata('gvw_opt_description');
const channelMeta = getCommandMetadata('gvw_opt_channel');
const xpMeta = getCommandMetadata('gvw_opt_xp');
const coinsMeta = getCommandMetadata('gvw_opt_coins');
const itemMeta = getCommandMetadata('gvw_opt_item');
const validationMeta = getCommandMetadata('gvw_opt_validation');
const idMeta = getCommandMetadata('gvw_opt_id');
const eventMeta = getCommandMetadata('gvw_opt_event');
const roleMeta = getCommandMetadata('gvw_opt_role');
const levelMeta = getCommandMetadata('gvw_opt_level');
const minMessagesMeta = getCommandMetadata('gvw_opt_min_messages');
const accountAgeMeta = getCommandMetadata('gvw_opt_account_age');
const memberAgeMeta = getCommandMetadata('gvw_opt_member_age');
const voteMeta = getCommandMetadata('gvw_opt_vote');

/**
 * Pose nom et description d'une sous-commande ou d'une option, dans les deux
 * langues. On renvoie l'objet recu plutot que le retour des setters : leur type
 * `this` ne se laisse pas generaliser proprement.
 */
function describe<T extends SharedNameAndDescription>(
  option: T,
  info: ReturnType<typeof getCommandMetadata>,
): T {
  option
    .setName(info.name)
    .setNameLocalizations(info.nameLocalizations)
    .setDescription(info.description)
    .setDescriptionLocalizations(info.descriptionLocalizations);
  return option;
}

// Pas de `setDefaultMemberPermissions` : Discord masquerait la commande aux
// rôles gestionnaires configurés dans l'onglet Configuration du dashboard, qui
// n'ont pas forcément « Gérer les messages ». Le droit est donc vérifié à
// l'exécution par `canManageGiveaways`.
const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((sub) =>
    describe(sub, startMeta)
      .addStringOption((o) => describe(o, prizeMeta).setRequired(false))
      .addIntegerOption((o) => describe(o, winnersMeta).setRequired(false))
      .addIntegerOption((o) => describe(o, durationMeta).setRequired(false))
      .addStringOption((o) => describe(o, templateMeta).setRequired(false).setAutocomplete(true))
      .addStringOption((o) => describe(o, descriptionMeta).setRequired(false))
      .addChannelOption((o) => describe(o, channelMeta).setRequired(false))
      .addIntegerOption((o) => describe(o, xpMeta).setRequired(false))
      .addIntegerOption((o) => describe(o, coinsMeta).setRequired(false))
      .addStringOption((o) => describe(o, itemMeta).setRequired(false).setAutocomplete(true))
      .addBooleanOption((o) => describe(o, validationMeta).setRequired(false))
      .addBooleanOption((o) => describe(o, eventMeta).setRequired(false))
      .addRoleOption((o) => describe(o, roleMeta).setRequired(false))
      .addIntegerOption((o) => describe(o, levelMeta).setRequired(false).setMinValue(1))
      .addIntegerOption((o) => describe(o, minMessagesMeta).setRequired(false).setMinValue(1))
      .addIntegerOption((o) => describe(o, accountAgeMeta).setRequired(false).setMinValue(1))
      .addIntegerOption((o) => describe(o, memberAgeMeta).setRequired(false).setMinValue(1))
      .addBooleanOption((o) => describe(o, voteMeta).setRequired(false))
  )
  .addSubcommand((sub) =>
    describe(sub, endMeta)
      .addStringOption((o) => describe(o, idMeta).setRequired(true))
  )
  .addSubcommand((sub) =>
    describe(sub, rerollMeta)
      .addStringOption((o) => describe(o, idMeta).setRequired(true))
  );

export const giveawayCommand = { data, } satisfies SlashCommandDefinition;
