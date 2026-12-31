import { SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

/**
 * /regle : citer un article du règlement dans le salon, par son numéro ou son
 * titre, plutôt que d'en poster une capture. La numérotation est celle du
 * règlement publié : articles actifs, dans l'ordre.
 */

const meta = getCommandMetadata('regulation_cmd');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addStringOption((o) =>
    o
      .setName('article')
      .setDescription(m.regulation_cmd_opt_article({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.regulation_cmd_opt_article({}, { locale: 'fr' }) })
      .setRequired(true)
      .setMaxLength(100)
      .setAutocomplete(true),
  );

export const regleCommand = { data } satisfies SlashCommandDefinition;
