use runique::prelude::*;

model! {
    BotErrorLog,
    table: "bot_error_logs",
    columns: camelCase,
    pk: id => Pk,
    {
        message: text [required],
        stack: text [nullable],
        // ex: "Command /algo", "Event messageCreate"
        source: text [nullable],
        created_at: timestamp [auto_now],
    },
}
