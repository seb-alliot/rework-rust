use runique::prelude::*;

// Serveurs mis en avant sur kotbo.fr (GET /api/public/stats) : ceux d'au moins
// 1000 membres, tenus à jour par chaque shard (featuredGuildsService.ts). Une
// ligne que plus aucun shard ne rafraîchit expire.
model! {
    FeaturedGuild,
    table: "featured_guilds",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        name: text [required],
        description: text [default: ""],
        icon_url: text [nullable],
        member_count: int [default: 0],
        last_seen_at: timestamp [auto_now],
        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (member_count) as "featured_guilds_memberCount_idx",
            (last_seen_at) as "featured_guilds_lastSeenAt_idx",
        ],
    },
}
