use runique::prelude::*;

// Provenance des emojis et stickers vus sur les serveurs, partagée entre tous
// les serveurs : un id n'est résolu qu'une fois, même quand la réponse est
// « inconnu ». Voir services/analytics/assetSourceService.ts.
model! {
    DiscordAssetSource,
    table: "discord_asset_sources",
    columns: camelCase,
    // id Discord de l'emoji ou du sticker
    pk: id => Pk,
    {
        // emoji | sticker
        kind: text [required],

        name: text [nullable],
        animated: bool [default: false],

        source_guild_id: text [nullable],
        source_guild_name: text [nullable],
        source_guild_icon: text [nullable],

        // pending | resolved | unknown
        status: text [default: "pending"],
        attempts: int [default: 0],
        checked_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    meta: {
        indexes: [
            (status, checked_at) as "discord_asset_sources_status_checkedAt_idx",
        ],
    },
}
