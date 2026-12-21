use runique::prelude::*;

model! {
    BotInstanceStats,
    table: "bot_instance_stats",
    columns: camelCase,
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
        first_seen_at: timestamp [auto_now],
        last_ping_at: timestamp [auto_now_update],
    },
    meta: {
        indexes: [
            (machine_fingerprint) as "bot_instance_stats_machineFingerprint_idx",
        ],
    },
}
