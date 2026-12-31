import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder, PermissionFlagsBits } from 'discord.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('b4_transcript');
const genererMeta = getCommandMetadata('b4_transcript_generer');
const listeMeta = getCommandMetadata('b4_transcript_liste');
const rechercherMeta = getCommandMetadata('b4_transcript_rechercher');
const supprimerMeta = getCommandMetadata('b4_transcript_supprimer');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .setDefaultMemberPermissions(PermissionFlagsBits.ManageMessages)
  .addSubcommand((sub) =>
    sub
      .setName(genererMeta.name)
      .setNameLocalizations(genererMeta.nameLocalizations)
      .setDescription(genererMeta.description)
      .setDescriptionLocalizations(genererMeta.descriptionLocalizations)
      .addIntegerOption((option) =>
        option
          .setName('nombre')
          .setDescription(m.b4_transcript_generer_opt_nombre({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_transcript_generer_opt_nombre({}, { locale: 'fr' }) })
          .setRequired(false)
          .setMinValue(1)
          .setMaxValue(5000)
      )
      .addStringOption((option) =>
        option
          .setName('temps')
          .setDescription(m.b4_transcript_generer_opt_temps({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_transcript_generer_opt_temps({}, { locale: 'fr' }) })
          .setRequired(false)
      )
      .addStringOption((option) =>
        option
          .setName('message_id')
          .setDescription(m.b4_transcript_generer_opt_messageid({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_transcript_generer_opt_messageid({}, { locale: 'fr' }) })
          .setRequired(false)
      )
      .addStringOption((option) =>
        option
          .setName('jusqua_message_id')
          .setDescription(m.b4_transcript_generer_opt_jusquamessageid({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_transcript_generer_opt_jusquamessageid({}, { locale: 'fr' }) })
          .setRequired(false)
      )
      .addStringOption((option) =>
        option
          .setName('jusqua_temps')
          .setDescription(m.b4_transcript_generer_opt_jusquatemps({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_transcript_generer_opt_jusquatemps({}, { locale: 'fr' }) })
          .setRequired(false)
      )
  )
  .addSubcommand((sub) =>
    sub
      .setName(listeMeta.name)
      .setNameLocalizations(listeMeta.nameLocalizations)
      .setDescription(listeMeta.description)
      .setDescriptionLocalizations(listeMeta.descriptionLocalizations)
      .addChannelOption((option) =>
        option
          .setName('salon')
          .setDescription(m.b4_transcript_liste_opt_salon({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_transcript_liste_opt_salon({}, { locale: 'fr' }) })
          .setRequired(false)
      )
  )
  .addSubcommand((sub) =>
    sub
      .setName(rechercherMeta.name)
      .setNameLocalizations(rechercherMeta.nameLocalizations)
      .setDescription(rechercherMeta.description)
      .setDescriptionLocalizations(rechercherMeta.descriptionLocalizations)
      .addStringOption((option) =>
        option
          .setName('requete')
          .setDescription(m.b4_transcript_rechercher_opt_requete({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_transcript_rechercher_opt_requete({}, { locale: 'fr' }) })
          .setRequired(true)
      )
  )
  .addSubcommand((sub) =>
    sub
      .setName(supprimerMeta.name)
      .setNameLocalizations(supprimerMeta.nameLocalizations)
      .setDescription(supprimerMeta.description)
      .setDescriptionLocalizations(supprimerMeta.descriptionLocalizations)
      .addStringOption((option) =>
        option
          .setName('id')
          .setDescription(m.b4_transcript_supprimer_opt_id({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.b4_transcript_supprimer_opt_id({}, { locale: 'fr' }) })
          .setRequired(true)
      )
  );

export const transcriptCommand = { data, } satisfies SlashCommandDefinition;
