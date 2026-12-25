use runique::prelude::*;

// Niveau d'habilitation défini par le serveur (« N3 », « Confidentiel »...).
// Informatif : aucun accès n'en dépend. Plus `rank` est grand, plus le niveau est élevé.
model! {
    StaffClearanceLevel,
    table: "staff_clearance_levels",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        color: text [nullable],
        rank: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "staff_clearance_levels_guildId_fkey",
        has_many: StaffMember via general_clearance_id as general_holders,
        has_many: StaffRole via clearance_level_id as roles,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "staff_clearance_levels_guildId_name_key",
        ],
        indexes: [
            (guild_id, rank) as "staff_clearance_levels_guildId_rank_idx",
        ],
    },
}
