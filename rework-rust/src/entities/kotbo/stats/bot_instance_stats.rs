use runique::prelude::*;

model! {
    BotInstanceStats,
    table: "bot_instance_stats",
    pk: id => Pk,
    {
        bot_client_id: text [required, unique],
        bot_name: text [required],
        bot_avatar_url: text [nullable],
        dashboard_url: text [nullable],
        guild_count: int [default: 0],
        user_count: int [default: 0],
        version: text [nullable],
        is_self_hosted: bool [default: false],
        machine_fingerprint: text [nullable],
        first_seen_at: timestamp_tz [auto_now],
        last_ping_at: timestamp_tz [auto_now_update],
    },
    meta: {
        indexes: [(machine_fingerprint)],
    },
}
