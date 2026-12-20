use runique::prelude::*;

// Poids appris par type de signal. guildId null = poids global par défaut.
model! {
    SpamSignalWeight,
    table: "spam_signal_weights",
    pk: id => Pk,
    {
        // null = global
        guild_id: text [nullable],
        signal_type: text [required],
        weight: float [default: 1.0],

        sample_size: int [default: 0],

        updated_at: timestamp_tz [auto_now_update],
        created_at: timestamp_tz [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, signal_type)],
        indexes: [(signal_type)],
    },
}
