import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c2_profil');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addUserOption((option) =>
    option
      .setName('utilisateur')
      .setDescription(m.c2_profil_opt_utilisateur({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c2_profil_opt_utilisateur({}, { locale: 'fr' }) })
      .setRequired(false),
  );

export const profilCommand = { data } satisfies SlashCommandDefinition;
