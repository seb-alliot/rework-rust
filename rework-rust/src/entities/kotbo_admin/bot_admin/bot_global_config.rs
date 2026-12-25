use runique::prelude::*;

model! {
    BotGlobalConfig,
    table: "bot_global_config",
    columns: camelCase,
    // ex: "MAINTENANCE_MODE"
    pk: key => Pk,
    {
        // JSON stringified value
        value: text [required],
        updated_at: timestamp [auto_now_update],
    },
}
