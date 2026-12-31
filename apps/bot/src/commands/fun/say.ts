import type { SlashCommandDefinition } from '../../commands.js';
import { PermissionFlagsBits, SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const COLOR_KEYS = ['blue', 'green', 'red', 'yellow', 'purple', 'dark', 'white'] as const;

const COLOR_CHOICES = COLOR_KEYS.map((key) => ({
  name: m[`b2_say_color_${key}`]({}, { locale: 'en' }),
  name_localizations: { fr: m[`b2_say_color_${key}`]({}, { locale: 'fr' }) },
  value: key,
}));

const meta = getCommandMetadata('b2_say');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageMessages)
  .addStringOption(option =>
    option
      .setName('message')
      .setDescription(m.b2_say_opt_message({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_say_opt_message({}, { locale: 'fr' }) })
      .setRequired(true)
      .setMaxLength(4000),
  )
  .addChannelOption(option =>
    option
      .setName('salon')
      .setDescription(m.b2_say_opt_salon({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_say_opt_salon({}, { locale: 'fr' }) })
      .setRequired(false),
  )
  .addStringOption(option =>
    option
      .setName('titre')
      .setDescription(m.b2_say_opt_titre({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_say_opt_titre({}, { locale: 'fr' }) })
      .setRequired(false)
      .setMaxLength(256),
  )
  .addStringOption(option =>
    option
      .setName('couleur')
      .setDescription(m.b2_say_opt_couleur({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_say_opt_couleur({}, { locale: 'fr' }) })
      .setRequired(false)
      .addChoices(...COLOR_CHOICES),
  )
  .addBooleanOption(option =>
    option
      .setName('anonyme')
      .setDescription(m.b2_say_opt_anonyme({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.b2_say_opt_anonyme({}, { locale: 'fr' }) })
      .setRequired(false),
  );

export const sayCommand = { data } satisfies SlashCommandDefinition;
