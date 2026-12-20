use runique::prelude::*;

// Corbeille des sanctions supprimées : instantané JSON de la ligne et ids des
// rapports/preuves qu'elle portait (leur sanctionId passe à null à la
// suppression). Permet de relire puis restaurer. Purgée après 90 jours.
model! {
    SanctionDeletion,
    table: "sanction_deletions",
    pk: id => Pk,
    {
        guild_id: text [required],
        sanction_id: text [required],
        snapshot: json [required],
        report_ids: json [default: "[]"],
        evidence_file_ids: json [default: "[]"],

        deleted_by_user_id: text [required],
        deleted_by_tag: text [nullable],
        deleted_at: timestamp_tz [auto_now],
        restored_at: timestamp_tz [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [
            (guild_id, deleted_at),
            (deleted_at),
        ],
    },
}
