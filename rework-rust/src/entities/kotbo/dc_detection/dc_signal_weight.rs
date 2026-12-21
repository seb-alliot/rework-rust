use runique::prelude::*;

// Poids appris par type de signal (recalibrage à partir des échantillons labellisés).
// guildId null = poids global par défaut. Un poids par guilde surcharge le global.
model! {
    DcSignalWeight,
    table: "dc_signal_weights",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = global
        guild_id: text [nullable],
        signal_type: text [required],
        weight: float [default: 1.0],

        // Nombre d'échantillons ayant servi au calcul (confiance du poids)
        sample_size: int [default: 0],

        updated_at: timestamp [auto_now_update],
        created_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "dc_signal_weights_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, signal_type) as "dc_signal_weights_guildId_signalType_key",
        ],
        indexes: [
            (signal_type) as "dc_signal_weights_signalType_idx",
        ],
    },
}
