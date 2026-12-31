import type { SlashCommandDefinition } from '../../commands.js';
import {
  SlashCommandBuilder,
  ChannelType,
  PermissionFlagsBits,
} from 'discord.js';
import {
  getCommandMetadata,
} from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b4_ch');
const analyseMeta = getCommandMetadata('b4_ch_analyse');
const activerMeta = getCommandMetadata('b4_ch_activer');
const desactiverMeta = getCommandMetadata('b4_ch_desactiver');
const configMeta = getCommandMetadata('b4_ch_config');
const archiverMeta = getCommandMetadata('b4_ch_archiver');

const MODE_CHOICES = [
  {
    name: m.b4_ch_mode_notify({}, { locale: 'en' }),
    name_localizations: { fr: m.b4_ch_mode_notify({}, { locale: 'fr' }) },
    value: 'NOTIFY',
  },
  {
    name: m.b4_ch_mode_auto({}, { locale: 'en' }),
    name_localizations: { fr: m.b4_ch_mode_auto({}, { locale: 'fr' }) },
    value: 'AUTO',
  },
];

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.Administrator)
  .addSubcommand(sub =>
    sub
      .setName(analyseMeta.name)
      .setNameLocalizations(analyseMeta.nameLocalizations)
      .setDescription(analyseMeta.description)
      .setDescriptionLocalizations(analyseMeta.descriptionLocalizations),
  )
  .addSubcommand(sub =>
    sub
      .setName(activerMeta.name)
      .setNameLocalizations(activerMeta.nameLocalizations)
      .setDescription(activerMeta.description)
      .setDescriptionLocalizations(activerMeta.descriptionLocalizations)
      .addChannelOption(opt =>
        opt
          .setName('salon-alertes')
          .setDescription(m.b4_ch_activer_opt_salon({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_ch_activer_opt_salon({}, { locale: 'fr' }) })
          .addChannelTypes(ChannelType.GuildText)
          .setRequired(false),
      ),
  )
  .addSubcommand(sub =>
    sub
      .setName(desactiverMeta.name)
      .setNameLocalizations(desactiverMeta.nameLocalizations)
      .setDescription(desactiverMeta.description)
      .setDescriptionLocalizations(desactiverMeta.descriptionLocalizations),
  )
  .addSubcommand(sub =>
    sub
      .setName(archiverMeta.name)
      .setNameLocalizations(archiverMeta.nameLocalizations)
      .setDescription(archiverMeta.description)
      .setDescriptionLocalizations(archiverMeta.descriptionLocalizations)
      .addChannelOption(opt =>
        opt
          .setName('salon')
          .setDescription(m.b4_ch_archiver_opt_salon({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_ch_archiver_opt_salon({}, { locale: 'fr' }) })
          .addChannelTypes(ChannelType.GuildText)
          .setRequired(true),
      ),
  )
  .addSubcommand(sub =>
    sub
      .setName(configMeta.name)
      .setNameLocalizations(configMeta.nameLocalizations)
      .setDescription(configMeta.description)
      .setDescriptionLocalizations(configMeta.descriptionLocalizations)
      .addStringOption(opt =>
        opt
          .setName('mode-split')
          .setDescription(m.b4_ch_config_opt_modesplit({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_ch_config_opt_modesplit({}, { locale: 'fr' }) })
          .addChoices(...MODE_CHOICES)
          .setRequired(false),
      )
      .addStringOption(opt =>
        opt
          .setName('mode-archive')
          .setDescription(m.b4_ch_config_opt_modearchive({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_ch_config_opt_modearchive({}, { locale: 'fr' }) })
          .addChoices(...MODE_CHOICES)
          .setRequired(false),
      )
      .addIntegerOption(opt =>
        opt
          .setName('periode')
          .setDescription(m.b4_ch_config_opt_periode({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_ch_config_opt_periode({}, { locale: 'fr' }) })
          .setMinValue(7)
          .setMaxValue(90)
          .setRequired(false),
      ),
  );

export const channelhealthCommand = { data } satisfies SlashCommandDefinition;
