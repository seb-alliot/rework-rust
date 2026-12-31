import { SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

/**
 * /kb : poste un article de la base de connaissances dans le salon, dans un
 * ticket ou ailleurs. Réservé au staff des tickets : c'est lui qui répond.
 */

const meta = getCommandMetadata('c7_kb');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addStringOption((o) =>
    o
      .setName('article')
      .setDescription(m.c7_kb_opt_article_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_kb_opt_article_desc({}, { locale: 'fr' }) })
      .setRequired(true)
      .setMaxLength(100)
      .setAutocomplete(true),
  );

export const kbCommand = { data, } satisfies SlashCommandDefinition;
