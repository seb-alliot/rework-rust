use runique::prelude::*;

model! {
    SanctionTable,
    table: "sanction_tables",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // Unique per guild, e.g. "Spam", "Insultes"
        name: text [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "sanction_tables_guildId_fkey",
        has_many: Sanction via sanction_table_id as sanctions,
        has_many: SanctionTier via table_id as tiers,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "sanction_tables_guildId_name_key",
        ],
    },
}
