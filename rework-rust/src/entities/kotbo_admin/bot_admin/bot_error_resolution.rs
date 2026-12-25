use runique::prelude::*;

// Group of errors declared fixed. Survives the purge of the logs, to tell the
// failure if it comes back.
model! {
    BotErrorResolution,
    table: "bot_error_resolutions",
    columns: camelCase,
    // Fingerprint of (message, source)
    pk: fingerprint => Pk,
    {
        message: text [required],
        source: text [nullable],
        version: text [required],
        resolved_by: text [required],
        resolved_at: timestamp [auto_now],
        regressed_at: timestamp [nullable],
    },
}
