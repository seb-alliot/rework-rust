import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b4_rescan');
const dcMeta = getCommandMetadata('b4_rescan_dc');
const dcScanMeta = getCommandMetadata('b4_rescan_dc_scan');
const pseudoMeta = getCommandMetadata('b4_rescan_pseudo');
const pseudoRescanMeta = getCommandMetadata('b4_rescan_pseudo_rescan');
const statsMeta = getCommandMetadata('b4_rescan_stats');
const statsRescanMeta = getCommandMetadata('b4_rescan_stats_rescan');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  // ──────────────────────────────────────────────────────────────────────────
  // Sous-groupe : dc (comptes récents)
  // ──────────────────────────────────────────────────────────────────────────
  .addSubcommandGroup((group) =>
    group
      .setName(dcMeta.name)
      .setNameLocalizations(dcMeta.nameLocalizations)
      .setDescription(dcMeta.description)
      .setDescriptionLocalizations(dcMeta.descriptionLocalizations)
      .addSubcommand((sub) =>
        sub
          .setName(dcScanMeta.name)
          .setNameLocalizations(dcScanMeta.nameLocalizations)
          .setDescription(dcScanMeta.description)
          .setDescriptionLocalizations(dcScanMeta.descriptionLocalizations)
          .addIntegerOption((opt) =>
            opt
              .setName('seuil_jours')
              .setDescription(m.b4_rescan_dc_scan_opt_seuil({}, { locale: 'en' }))
              .setDescriptionLocalizations({ fr: m.b4_rescan_dc_scan_opt_seuil({}, { locale: 'fr' }) })
              .setMinValue(1)
              .setMaxValue(30)
              .setRequired(false)
          )
      )
  )
  // ──────────────────────────────────────────────────────────────────────────
  // Sous-groupe : pseudo (modération des pseudos)
  // ──────────────────────────────────────────────────────────────────────────
  .addSubcommandGroup((group) =>
    group
      .setName(pseudoMeta.name)
      .setNameLocalizations(pseudoMeta.nameLocalizations)
      .setDescription(pseudoMeta.description)
      .setDescriptionLocalizations(pseudoMeta.descriptionLocalizations)
      .addSubcommand((sub) =>
        sub
          .setName(pseudoRescanMeta.name)
          .setNameLocalizations(pseudoRescanMeta.nameLocalizations)
          .setDescription(pseudoRescanMeta.description)
          .setDescriptionLocalizations(pseudoRescanMeta.descriptionLocalizations)
      )
  )
  // ──────────────────────────────────────────────────────────────────────────
  // Sous-groupe : stats (reconstruction des statistiques)
  // ──────────────────────────────────────────────────────────────────────────
  .addSubcommandGroup((group) =>
    group
      .setName(statsMeta.name)
      .setNameLocalizations(statsMeta.nameLocalizations)
      .setDescription(statsMeta.description)
      .setDescriptionLocalizations(statsMeta.descriptionLocalizations)
      .addSubcommand((sub) =>
        sub
          .setName(statsRescanMeta.name)
          .setNameLocalizations(statsRescanMeta.nameLocalizations)
          .setDescription(statsRescanMeta.description)
          .setDescriptionLocalizations(statsRescanMeta.descriptionLocalizations)
          .addBooleanOption((opt) =>
            opt
              .setName('forcer')
              .setDescription(m.b4_rescan_stats_rescan_opt_forcer({}, { locale: 'en' }))
              .setDescriptionLocalizations({ fr: m.b4_rescan_stats_rescan_opt_forcer({}, { locale: 'fr' }) })
              .setRequired(false)
          )
      )
  );

export const rescanCommand = { data } satisfies SlashCommandDefinition;
