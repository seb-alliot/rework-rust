import { SlashCommandBuilder } from 'discord.js';
import type { SlashCommandDefinition } from '../../commands.js';
import { getCommandMetadata } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

const meta = getCommandMetadata('c1_absent');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((subcommand) =>
    subcommand
      .setName('declarer')
      .setDescription(m.c1_absent_declarer_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c1_absent_declarer_desc({}, { locale: 'fr' }) })
      .addStringOption((option) =>
        option
          .setName('type')
          .setDescription(m.c1_absent_type_opt({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_absent_type_opt({}, { locale: 'fr' }) })
          .setRequired(true)
          .addChoices(
            { name: m.c1_absent_type_conge({}, { locale: 'en' }), value: 'Conge', name_localizations: { fr: m.c1_absent_type_conge({}, { locale: 'fr' }) } },
            { name: m.c1_absent_type_maladie({}, { locale: 'en' }), value: 'Maladie', name_localizations: { fr: m.c1_absent_type_maladie({}, { locale: 'fr' }) } },
            { name: m.c1_absent_type_personnel({}, { locale: 'en' }), value: 'Personnel', name_localizations: { fr: m.c1_absent_type_personnel({}, { locale: 'fr' }) } },
            { name: m.c1_absent_type_autre({}, { locale: 'en' }), value: 'Autre', name_localizations: { fr: m.c1_absent_type_autre({}, { locale: 'fr' }) } },
          ),
      )
      .addStringOption((option) =>
        option
          .setName('debut')
          .setDescription(m.c1_absent_debut_opt({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_absent_debut_opt({}, { locale: 'fr' }) })
          .setRequired(true),
      )
      .addStringOption((option) =>
        option
          .setName('raison')
          .setDescription(m.c1_absent_raison_opt({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_absent_raison_opt({}, { locale: 'fr' }) })
          .setRequired(true),
      )
      .addUserOption((option) =>
        option
          .setName('superieur')
          .setDescription(m.c1_absent_superieur_opt({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_absent_superieur_opt({}, { locale: 'fr' }) })
          .setRequired(true),
      )
      .addStringOption((option) =>
        option
          .setName('fin')
          .setDescription(m.c1_absent_fin_opt({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_absent_fin_opt({}, { locale: 'fr' }) })
          .setRequired(false),
      )
      .addStringOption((option) =>
        option
          .setName('message')
          .setDescription(m.c1_absent_message_opt({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_absent_message_opt({}, { locale: 'fr' }) })
          .setRequired(false),
      )
      .addBooleanOption((option) =>
        option
          .setName('notifier_mention')
          .setDescription(m.c1_absent_notifier_opt({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_absent_notifier_opt({}, { locale: 'fr' }) })
          .setRequired(false),
      ),
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('terminer')
      .setDescription(m.c1_absent_terminer_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c1_absent_terminer_desc({}, { locale: 'fr' }) })
      .addStringOption((option) =>
        option
          .setName('absence_id')
          .setDescription(m.c1_absent_absence_id_opt({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_absent_absence_id_opt({}, { locale: 'fr' }) })
          .setRequired(false),
      )
      .addUserOption((option) =>
        option
          .setName('staff')
          .setDescription(m.c1_absent_staff_opt({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_absent_staff_opt({}, { locale: 'fr' }) })
          .setRequired(false),
      )
      .addStringOption((option) =>
        option
          .setName('note')
          .setDescription(m.c1_absent_note_opt({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c1_absent_note_opt({}, { locale: 'fr' }) })
          .setRequired(false),
      ),
  );

export const absentCommand = { data } satisfies SlashCommandDefinition;
