use runique::prelude::*;

// Salon verrouillé par /protection lockdown, avec l'état d'origine des permissions touchées
// pour les rendre à l'identique au déverrouillage.
model! {
    ChannelLockdown,
    table: "channel_lockdowns",
    columns: camelCase,
    pk: (guild_id, channel_id),
    {
        guild_id: text [required],
        channel_id: text [required],
        // { permission: "allow" | "deny" | "neutral" } pour @everyone, puis pour le bot lui-même
        everyone_was: json_binary [required],
        bot_was: json_binary [nullable],
        reason: text [nullable],
        locked_by_id: text [required],
        locked_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "channel_lockdowns_guildId_fkey",
    },
}
