use runique::prelude::*;

// Comptes bannis détectés comme supprimés par Discord (cron d'hygiène des bans).
// Permet de notifier le staff une seule fois et de proposer le nettoyage.
model! {
    BanHygieneRecord,
    table: "ban_hygiene_records",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        // Dernier tag connu avant suppression
        user_tag: text [nullable],

        detected_deleted_at: timestamp [auto_now],
        notified_at: timestamp [nullable],
        unbanned_at: timestamp [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ban_hygiene_records_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id) as "ban_hygiene_records_guildId_userId_key",
        ],
        indexes: [
            (guild_id, unbanned_at) as "ban_hygiene_records_guildId_unbannedAt_idx",
        ],
    },
}
