use runique::prelude::*;

// Corbeille des sanctions supprimées : instantané JSON de la ligne et ids des
// rapports/preuves qu'elle portait (leur sanctionId passe à null à la
// suppression). Permet de relire puis restaurer. Purgée après 90 jours.
model! {
    SanctionDeletion,
    table: "sanction_deletions",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        sanction_id: text [required],
        snapshot: json_binary [required],
        report_ids: array(text) [nullable, default: []],
        evidence_file_ids: array(text) [nullable, default: []],

        deleted_by_user_id: text [required],
        deleted_by_tag: text [nullable],
        deleted_at: timestamp [auto_now],
        restored_at: timestamp [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "sanction_deletions_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, deleted_at) as "sanction_deletions_guildId_deletedAt_idx",
            (deleted_at) as "sanction_deletions_deletedAt_idx",
        ],
    },
}
