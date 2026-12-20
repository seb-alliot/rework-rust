use runique::prelude::*;

model! {
    GuildLogEventConfig,
    table: "guild_log_event_configs",
    pk: id => Pk,
    {
        guild_id: text [required],
        // ex: "message_delete", "voice_activity", etc.
        event_type: text [required],
        enabled: bool [default: true],
        // Salon Discord spécifique (null = salon par défaut)
        channel_id: text [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, event_type)],
    },
}
