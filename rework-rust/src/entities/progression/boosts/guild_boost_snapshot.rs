use runique::prelude::*;

model! {
    GuildBoostSnapshot,
    table: "guild_boost_snapshots",
    columns: camelCase,
    pk: (guild_id, date_key),
    {
        guild_id: text [required],
        // AAAA-MM-JJ (UTC)
        date_key: text [required],
        boost_count: int [required],
        booster_count: int [required],
        tier: int [required],
    },
}
