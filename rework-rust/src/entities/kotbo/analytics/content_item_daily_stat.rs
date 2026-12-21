use runique::prelude::*;

// Classements de contenu (emojis, stickers, réactions, domaines) par jour.
// Chaque occurrence incrémente deux lignes : une par salon (userId = "") et
// une par membre (channelId = ""). Le total serveur est la somme des lignes
// par salon. Croiser salon ET membre n'est pas prévu : ce serait le produit
// des deux, pour un gain marginal.
model! {
    ContentItemDailyStat,
    table: "content_item_daily_stats",
    columns: camelCase,
    pk: (guild_id, date_key, kind, key, channel_id, user_id),
    {
        guild_id: text [required],
        // YYYY-MM-DD
        date_key: text [required],
        // emoji_unicode | emoji_guild | emoji_external | sticker_guild |
        // sticker_external | sticker_standard | reaction_unicode | reaction_guild |
        // reaction_external | domain
        kind: text [required],
        // id d'emoji ou de sticker, caractère Unicode, domaine
        key: text [required],
        channel_id: text [default: ""],
        user_id: text [default: ""],
        count: int [default: 0],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "content_item_daily_stats_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, user_id, date_key) as "content_item_daily_stats_guildId_userId_dateKey_idx",
        ],
    },
}
