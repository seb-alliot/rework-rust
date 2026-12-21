use runique::prelude::*;

// Poids appris par type de signal. guildId null = poids global par défaut.
model! {
    SpamSignalWeight,
    table: "spam_signal_weights",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = global
        guild_id: text [nullable],
        signal_type: text [required],
        weight: float [default: 1.0],

        sample_size: int [default: 0],

        updated_at: timestamp [auto_now_update],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "spam_signal_weights_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, signal_type) as "spam_signal_weights_guildId_signalType_key",
        ],
        indexes: [
            (signal_type) as "spam_signal_weights_signalType_idx",
        ],
    },
}
