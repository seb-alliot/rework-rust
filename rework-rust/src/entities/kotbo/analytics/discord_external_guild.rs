use runique::prelude::*;

// Metadonnees persistees des serveurs Discord (serveurs tiers vus via tags/emojis/stickers
// et serveurs visites par le bot, conserves jusqu'a 3 ans apres son depart).
model! {
    DiscordExternalGuild,
    table: "discord_external_guilds",
    pk: guild_id => Pk,
    {
        name: text [required],
        icon: text [nullable],
        description: text [nullable],
        member_count: int [nullable],
        online_count: int [nullable],
        tag: text [nullable],
        badge: text [nullable],
        source: text [default: "tag"],
        bot_present: bool [default: false],
        bot_left_at: timestamp_tz [nullable],
        last_seen_at: timestamp_tz [auto_now],
        resolved_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    meta: {
        indexes: [(bot_present, bot_left_at)],
    },
}
