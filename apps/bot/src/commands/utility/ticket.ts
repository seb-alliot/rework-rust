import type { SlashCommandDefinition } from '../../commands.js';
import { SlashCommandBuilder } from 'discord.js';
import { DELETION_LOCK_DURATIONS } from '../../services/features/ticketLifecycleService.js';
import { PAUSE_DURATIONS, STAFF_NOTE_MAX_LENGTH } from '../../services/features/ticketCloseRequestService.js';
import { TRANSFER_REASON_MAX_LENGTH } from '../../services/features/ticketTransferService.js';
import { getCommandMetadata, localizedChoice } from '../../utils/i18n.js';
import * as m from '../../lib/paraglide/messages.js';

/** Noms des langues, écrits dans la leur : ils ne se traduisent pas. */
const TRANSLATE_CHOICES: Record<string, string> = {
  fr: 'Français', en: 'English', es: 'Español', de: 'Deutsch', it: 'Italiano', pt: 'Português',
  nl: 'Nederlands', pl: 'Polski', tr: 'Türkçe', ar: 'العربية', ja: '日本語', ko: '한국어', zh: '中文',
};
const meta = getCommandMetadata('c7_ticket');

const data = new SlashCommandBuilder()
  .setName(meta.name)
  .setNameLocalizations(meta.nameLocalizations)
  .setDescription(meta.description)
  .setDescriptionLocalizations(meta.descriptionLocalizations)
  .addSubcommand((subcommand) =>
    subcommand
      .setName('open')
      .setDescription(m.c7_ticket_open_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_open_desc({}, { locale: 'fr' }) })
      .addStringOption((opt) =>
        opt
          .setName('serveur')
          .setDescription(m.c7_ticket_open_opt_serveur_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_open_opt_serveur_desc({}, { locale: 'fr' }) }),
      ),
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('claim')
      .setDescription(m.c7_ticket_claim_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_claim_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('info')
      .setDescription(m.c7_ticket_info_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_info_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('close')
      .setDescription(m.c7_ticket_close_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_close_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('reopen')
      .setDescription(m.c7_ticket_reopen_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_reopen_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('delete')
      .setDescription(m.c7_ticket_delete_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_delete_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('archive')
      .setDescription(m.c7_ticket_archive_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_archive_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('unarchive')
      .setDescription(m.c7_ticket_unarchive_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_unarchive_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('lock')
      .setDescription(m.c7_ticket_lock_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_lock_desc({}, { locale: 'fr' }) })
      .addStringOption((option) =>
        option
          .setName('duree')
          .setDescription(m.c7_ticket_lock_opt_duree_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_lock_opt_duree_desc({}, { locale: 'fr' }) })
          .setRequired(true)
          .addChoices(...DELETION_LOCK_DURATIONS.map((d) => localizedChoice(d.labelKey, d.value)))
      )
      .addStringOption((option) =>
        option
          .setName('raison')
          .setDescription(m.c7_ticket_lock_opt_raison_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_lock_opt_raison_desc({}, { locale: 'fr' }) })
          .setMaxLength(400)
      )
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('unlock')
      .setDescription(m.c7_ticket_unlock_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_unlock_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('rename')
      .setDescription(m.c7_ticket_rename_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_rename_desc({}, { locale: 'fr' }) })
      .addStringOption((option) =>
        option
          .setName('nom')
          .setDescription(m.c7_ticket_rename_opt_nom_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_rename_opt_nom_desc({}, { locale: 'fr' }) })
          .setRequired(true)
      )
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('add')
      .setDescription(m.c7_ticket_add_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_add_desc({}, { locale: 'fr' }) })
      .addMentionableOption((option) =>
        option
          .setName('cible')
          .setDescription(m.c7_ticket_add_opt_cible_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_add_opt_cible_desc({}, { locale: 'fr' }) })
          .setRequired(true)
      )
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('remove')
      .setDescription(m.c7_ticket_remove_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_remove_desc({}, { locale: 'fr' }) })
      .addMentionableOption((option) =>
        option
          .setName('cible')
          .setDescription(m.c7_ticket_remove_opt_cible_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_remove_opt_cible_desc({}, { locale: 'fr' }) })
          .setRequired(true)
      )
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('close-request')
      .setDescription(m.c7_ticket_closerequest_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_closerequest_desc({}, { locale: 'fr' }) })
      .addIntegerOption((option) =>
        option
          .setName('delai')
          .setDescription(m.c7_ticket_closerequest_opt_delai_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_closerequest_opt_delai_desc({}, { locale: 'fr' }) })
          .setMinValue(1)
          .setMaxValue(168)
      )
      .addStringOption((option) =>
        option
          .setName('raison')
          .setDescription(m.c7_ticket_closerequest_opt_raison_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_closerequest_opt_raison_desc({}, { locale: 'fr' }) })
          .setMaxLength(400)
      )
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('pause')
      .setDescription(m.c7_ticket_pause_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_pause_desc({}, { locale: 'fr' }) })
      .addStringOption((option) =>
        option
          .setName('duree')
          .setDescription(m.c7_ticket_pause_opt_duree_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_pause_opt_duree_desc({}, { locale: 'fr' }) })
          .addChoices(...Object.keys(PAUSE_DURATIONS).map((key) => ({ name: key, value: key })))
      )
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('resume')
      .setDescription(m.c7_ticket_resume_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_resume_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('note')
      .setDescription(m.c7_ticket_note_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_note_desc({}, { locale: 'fr' }) })
      .addStringOption((option) =>
        option
          .setName('texte')
          .setDescription(m.c7_ticket_note_opt_texte_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_note_opt_texte_desc({}, { locale: 'fr' }) })
          .setMaxLength(STAFF_NOTE_MAX_LENGTH)
      )
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('move')
      .setDescription(m.c7_ticket_move_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_move_desc({}, { locale: 'fr' }) })
      .addStringOption((option) =>
        option
          .setName('type')
          .setDescription(m.c7_ticket_move_opt_type_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_move_opt_type_desc({}, { locale: 'fr' }) })
          .setRequired(true)
          .setAutocomplete(true)
      )
      .addStringOption((option) =>
        option
          .setName('raison')
          .setDescription(m.c7_ticket_move_opt_raison_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_move_opt_raison_desc({}, { locale: 'fr' }) })
          .setMaxLength(TRANSFER_REASON_MAX_LENGTH)
      )
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('issue')
      .setDescription(m.c7_ticket_issue_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_issue_desc({}, { locale: 'fr' }) })
      .addStringOption((option) =>
        option
          .setName('titre')
          .setDescription(m.c7_ticket_issue_opt_titre_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_issue_opt_titre_desc({}, { locale: 'fr' }) })
          .setRequired(true)
          .setMaxLength(200)
      )
      .addStringOption((option) =>
        option
          .setName('resume')
          .setDescription(m.c7_ticket_issue_opt_resume_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_issue_opt_resume_desc({}, { locale: 'fr' }) })
          .setMaxLength(1500)
      )
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('summarize')
      .setDescription(m.c7_ticket_summarize_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_summarize_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('translate')
      .setDescription(m.c7_ticket_translate_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_translate_desc({}, { locale: 'fr' }) })
      .addStringOption((option) =>
        option
          .setName('langue')
          .setDescription(m.c7_ticket_translate_opt_langue_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_translate_opt_langue_desc({}, { locale: 'fr' }) })
          .setRequired(true)
          .addChoices(...Object.entries(TRANSLATE_CHOICES).map(([value, name]) => ({ name, value })))
      )
      .addStringOption((option) =>
        option
          .setName('texte')
          .setDescription(m.c7_ticket_translate_opt_texte_desc({}, { locale: 'en' }))
          .setDescriptionLocalizations({ fr: m.c7_ticket_translate_opt_texte_desc({}, { locale: 'fr' }) })
          .setMaxLength(2000)
      )
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('draft')
      .setDescription(m.c7_ticket_draft_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_draft_desc({}, { locale: 'fr' }) })
  )
  .addSubcommand((subcommand) =>
    subcommand
      .setName('rate')
      .setDescription(m.c7_ticket_rate_desc({}, { locale: 'en' }))
      .setDescriptionLocalizations({ fr: m.c7_ticket_rate_desc({}, { locale: 'fr' }) })
  );

export const ticketCommand = { data, } satisfies SlashCommandDefinition;
