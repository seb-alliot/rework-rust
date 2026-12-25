use runique::prelude::*;

model! {
    WellbeingCase,
    table: "wellbeing_cases",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        subject_user_id: text [nullable],
        subject_name: text [required],
        title: text [required],
        // SOUTIEN | MEDIATION | SIGNALEMENT | SUIVI
        category: text [default: "SOUTIEN"],
        // LOW | NORMAL | HIGH | CRITICAL
        severity: text [default: "NORMAL"],
        // OPEN | MONITORING | CLOSED
        status: text [default: "OPEN"],
        // Titre, personne concernée et résumé sont chiffrés (wellbeingCrypto).
        summary: text [required],
        created_by_id: text [required],
        created_by_name: text [required],
        // DASHBOARD | DISCORD | TICKET | DISTRESS
        source: text [default: "DASHBOARD"],
        // Ticket transféré à la cellule : un ticket ne devient qu'un seul dossier.
        ticket_id: text [nullable, unique],
        // Référent du dossier et prochaine échéance de suivi.
        assignee_id: text [nullable],
        review_at: timestamp [nullable],
        review_reminded_at: timestamp [nullable],
        stale_reminded_at: timestamp [nullable],
        // Dernier geste réel (création, modification, note) : les relances ne le déplacent pas.
        last_activity_at: timestamp [auto_now],
        // Corbeille : un dossier supprimé reste restaurable 30 jours, puis il est purgé.
        deleted_at: timestamp [nullable],
        deleted_by_id: text [nullable],
        deleted_by_name: text [nullable],
        // Effacement anticipé de la corbeille, à valider par une seconde personne.
        purge_requested_by_id: text [nullable],
        purge_requested_by_name: text [nullable],
        purge_requested_at: timestamp [nullable],
        // Annonce de l'effacement d'un dossier fermé, envoyée une semaine avant.
        purge_warned_at: timestamp [nullable],
        // Signalement Discord : empreinte du code de suivi remis à son auteur (le code n'est pas gardé).
        tracking_code_hash: text [nullable, unique],
        // Motif de clôture (RESOLVED | REFERRED | NO_FOLLOWUP | DUPLICATE), vidé à la réouverture.
        closed_reason: text [nullable],
        // Dossier résolu : rappel de prendre des nouvelles, et sa date d'envoi.
        follow_up_at: timestamp [nullable],
        follow_up_sent_at: timestamp [nullable],
        // Référent du réseau : membre de la cellule d'un autre serveur du réseau,
        // qui lit et annote ce dossier depuis la cellule de son serveur.
        network_referent_id: text [nullable],
        network_referent_guild_id: text [nullable],
        // Étape de travail (colonne ajoutée par la cellule) ; le statut ne change pas.
        stage: text [nullable],
        // Étiquettes de la cellule posées sur le dossier.
        tag_ids: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "wellbeing_cases_guildId_fkey",
        has_many: WellbeingReporterMessage via case_id as reporter_messages,
        has_many: WellbeingCaseNote via case_id as notes,
        has_many: WellbeingCaseAttachment via case_id as attachments,
        has_many: WellbeingCaseTask via case_id as tasks,
        has_many: WellbeingCaseEvent via case_id as events,
    },
    meta: {
        indexes: [
            (guild_id, status) as "wellbeing_cases_guildId_status_idx",
            (status, review_at) as "wellbeing_cases_status_reviewAt_idx",
            (guild_id, deleted_at) as "wellbeing_cases_guildId_deletedAt_idx",
            (status, follow_up_at) as "wellbeing_cases_status_followUpAt_idx",
            (network_referent_id) as "wellbeing_cases_networkReferentId_idx",
        ],
    },
}
