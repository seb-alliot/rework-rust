/**
 * `/starlight` : les auteurs les plus souvent à la une, et le bilan d'un
 * membre. Les messages retirés par le staff ne comptent pas.
 */
import { SlashCommandBuilder } from 'discord.js';
import { STARBOARD_PERIODS, type StarboardPeriod } from '@kotbo/shared';
import { getCommandMetadata, type BotLocale } from '../../utils/i18n.js';
import type { SlashCommandDefinition } from '../../commands.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('starlight_cmd');
const topMeta = getCommandMetadata('starlight_cmd_top');
const profileMeta = getCommandMetadata('starlight_cmd_profile');

const PERIOD_LABEL: Record<StarboardPeriod, (locale: BotLocale) => string> = {
  week: (locale) => m.starlight_period_week({}, { locale }),
  month: (locale) => m.starlight_period_month({}, { locale }),
  all: (locale) => m.starlight_period_all({}, { locale }),
};

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((sub) => sub
    .setName(topMeta.name)
    .setNameLocalizations(topMeta.nameLocalizations)
    .setDescription(topMeta.description)
    .setDescriptionLocalizations(topMeta.descriptionLocalizations)
    .addStringOption((opt) => opt
      .setName('periode')
      .setDescription(m.starlight_cmd_top_opt_periode({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.starlight_cmd_top_opt_periode({}, { locale: 'fr' }) })
      .addChoices(...STARBOARD_PERIODS.map((period) => ({
        name: PERIOD_LABEL[period]('en'),
        name_localizations: { fr: PERIOD_LABEL[period]('fr') },
        value: period,
      })))))
  .addSubcommand((sub) => sub
    .setName(profileMeta.name)
    .setNameLocalizations(profileMeta.nameLocalizations)
    .setDescription(profileMeta.description)
    .setDescriptionLocalizations(profileMeta.descriptionLocalizations)
    .addUserOption((opt) => opt
      .setName('membre')
      .setDescription(m.starlight_cmd_profile_opt_membre({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.starlight_cmd_profile_opt_membre({}, { locale: 'fr' }) })));

export const starlightCommand = { data, } satisfies SlashCommandDefinition;
