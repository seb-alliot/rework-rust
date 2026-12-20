use runique::prelude::*;

// Comptes bannis détectés comme supprimés par Discord (cron d'hygiène des bans).
// Permet de notifier le staff une seule fois et de proposer le nettoyage.
model! {
    BanHygieneRecord,
    table: "ban_hygiene_records",
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        // Dernier tag connu avant suppression
        user_tag: text [nullable],

        detected_deleted_at: timestamp_tz [auto_now],
        notified_at: timestamp_tz [nullable],
        unbanned_at: timestamp_tz [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id)],
        indexes: [(guild_id, unbanned_at)],
    },
}
