use runique::prelude::*;

// Salon verrouillé par /protection lockdown, avec l'état d'origine des permissions touchées
// pour les rendre à l'identique au déverrouillage.
model! {
    ChannelLockdown,
    table: "channel_lockdowns",
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        // { permission: "allow" | "deny" | "neutral" } pour @everyone, puis pour le bot lui-même
        everyone_was: json [required],
        bot_was: json [nullable],
        reason: text [nullable],
        locked_by_id: text [required],
        locked_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, channel_id)],
    },
}
