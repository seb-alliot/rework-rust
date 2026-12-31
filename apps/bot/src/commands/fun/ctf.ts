import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b5_ctf');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand(sub =>
    sub
      .setName('claim')
      .setDescription(m.b5_ctf_claim_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b5_ctf_claim_desc({}, { locale: 'fr' }) })
      .addStringOption(opt =>
        opt
          .setName('flag')
          .setDescription(m.b5_ctf_flag_opt_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b5_ctf_flag_opt_desc({}, { locale: 'fr' }) })
          .setRequired(true)
      )
  );

export const ctfCommand = { data } satisfies SlashCommandDefinition;
