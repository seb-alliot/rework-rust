import { SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { getCommandMetadata, type BotLocale } from '../../utils/i18n.js';
import { REPUTATION_PERIODS, type ReputationPeriod } from '@kotbo/shared';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b2_rep');
const giveMeta = getCommandMetadata('b2_rep_give');
const checkMeta = getCommandMetadata('b2_rep_check');
const topMeta = getCommandMetadata('b2_rep_top');

const PERIOD_LABEL: Record<ReputationPeriod, (locale: BotLocale) => string> = {
  week: (locale) => m.b2_rep_period_week({}, { locale }),
  month: (locale) => m.b2_rep_period_month({}, { locale }),
  all: (locale) => m.b2_rep_period_all({}, { locale }),
};

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((sub) =>
    sub.setName(giveMeta.name)
      .setNameLocalizations(giveMeta.nameLocalizations)
      .setDescription(giveMeta.description)
      .setDescriptionLocalizations(giveMeta.descriptionLocalizations)
      .addUserOption((opt) => opt
        .setName('membre')
        .setDescription(m.b2_rep_give_opt_membre({}, { locale: 'en' }))
        .setDescriptionLocalizations({ fr: m.b2_rep_give_opt_membre({}, { locale: 'fr' }) })
        .setRequired(true))
      .addStringOption((opt) => opt
        .setName('raison')
        .setDescription(m.b2_rep_give_opt_raison({}, { locale: 'en' }))
        .setDescriptionLocalizations({ fr: m.b2_rep_give_opt_raison({}, { locale: 'fr' }) })))
  .addSubcommand((sub) =>
    sub.setName(checkMeta.name)
      .setNameLocalizations(checkMeta.nameLocalizations)
      .setDescription(checkMeta.description)
      .setDescriptionLocalizations(checkMeta.descriptionLocalizations)
      .addUserOption((opt) => opt
        .setName('membre')
        .setDescription(m.b2_rep_check_opt_membre({}, { locale: 'en' }))
        .setDescriptionLocalizations({ fr: m.b2_rep_check_opt_membre({}, { locale: 'fr' }) })))
  .addSubcommand((sub) =>
    sub.setName(topMeta.name)
      .setNameLocalizations(topMeta.nameLocalizations)
      .setDescription(topMeta.description)
      .setDescriptionLocalizations(topMeta.descriptionLocalizations)
      .addStringOption((opt) => opt
        .setName('periode')
        .setDescription(m.b2_rep_top_opt_periode({}, { locale: 'en' }))
        .setDescriptionLocalizations({ fr: m.b2_rep_top_opt_periode({}, { locale: 'fr' }) })
        .addChoices(...REPUTATION_PERIODS.map((period) => ({
          name: PERIOD_LABEL[period]('en'),
          name_localizations: { fr: PERIOD_LABEL[period]('fr') },
          value: period,
        })))));

export const repCommand = { data, } satisfies SlashCommandDefinition;
