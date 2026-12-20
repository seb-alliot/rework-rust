use runique::prelude::*;

model! {
    SanctionTable,
    table: "sanction_tables",
    pk: id => Pk,
    {
        guild_id: text [required],
        // Unique per guild, e.g. "Spam", "Insultes"
        name: text [required],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: Sanction via sanction_table_id as sanctions,
        has_many: SanctionTier via table_id as tiers,
    },
    meta: {
        unique_together: [(guild_id, name)],
    },
}
