import { SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

/**
 * /wiki : chercher une page du wiki du site et l'afficher dans le salon.
 *
 * La réponse est visible de tous : seules les pages publiques du wiki sont
 * proposées, jamais une page réservée à des rôles ou au staff.
 */

const meta = getCommandMetadata('site_cmd_wiki');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addStringOption((o) =>
    o
      .setName('page')
      .setDescription(m.site_cmd_wiki_opt_query({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.site_cmd_wiki_opt_query({}, { locale: 'fr' }) })
      .setRequired(true)
      .setMaxLength(100)
      .setAutocomplete(true),
  );

export const wikiCommand = { data } satisfies SlashCommandDefinition;
