import type { SlashCommandDefinition } from '../../commands.js';
import {
  SlashCommandBuilder,
} from 'discord.js';
import {
  getCommandMetadata,
} from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c1_devutils');
const jwtMeta = getCommandMetadata('c1_devutils_jwt');
const base64Meta = getCommandMetadata('c1_devutils_base64');
const hashMeta = getCommandMetadata('c1_devutils_hash');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand(sub =>
    sub
      .setName(jwtMeta.name)
      .setNameLocalizations(jwtMeta.nameLocalizations)
      .setDescription(jwtMeta.description)
      .setDescriptionLocalizations(jwtMeta.descriptionLocalizations)
      .addStringOption(option =>
        option
          .setName('token')
          .setDescription(m.c1_devutils_jwt_opt_token({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_devutils_jwt_opt_token({}, { locale: 'fr' }) })
          .setRequired(true)
      )
  )
  .addSubcommand(sub =>
    sub
      .setName(base64Meta.name)
      .setNameLocalizations(base64Meta.nameLocalizations)
      .setDescription(base64Meta.description)
      .setDescriptionLocalizations(base64Meta.descriptionLocalizations)
      .addStringOption(option =>
        option
          .setName('action')
          .setDescription(m.c1_devutils_base64_opt_action({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_devutils_base64_opt_action({}, { locale: 'fr' }) })
          .setRequired(true)
          .addChoices(
            {
              name: m.c1_devutils_base64_choice_encode({}, { locale: 'en' }),
              name_localizations: { fr: m.c1_devutils_base64_choice_encode({}, { locale: 'fr' }) },
              value: 'encode',
            },
            {
              name: m.c1_devutils_base64_choice_decode({}, { locale: 'en' }),
              name_localizations: { fr: m.c1_devutils_base64_choice_decode({}, { locale: 'fr' }) },
              value: 'decode',
            }
          )
      )
      .addStringOption(option =>
        option
          .setName('content')
          .setDescription(m.c1_devutils_base64_opt_content({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_devutils_base64_opt_content({}, { locale: 'fr' }) })
          .setRequired(true)
      )
  )
  .addSubcommand(sub =>
    sub
      .setName(hashMeta.name)
      .setNameLocalizations(hashMeta.nameLocalizations)
      .setDescription(hashMeta.description)
      .setDescriptionLocalizations(hashMeta.descriptionLocalizations)
      .addStringOption(option =>
        option
          .setName('content')
          .setDescription(m.c1_devutils_hash_opt_content({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_devutils_hash_opt_content({}, { locale: 'fr' }) })
          .setRequired(true)
      )
  );

export const devutilsCommand = { data } satisfies SlashCommandDefinition;
