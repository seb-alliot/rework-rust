use runique::prelude::*;

model! {
    BotGlobalConfig,
    table: "bot_global_config",
    // ex: "MAINTENANCE_MODE"
    pk: key => Pk,
    {
        // JSON stringified value
        value: text [required],
        updated_at: timestamp_tz [auto_now_update],
    },
}
