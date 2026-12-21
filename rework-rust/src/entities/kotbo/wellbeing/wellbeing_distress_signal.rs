use runique::prelude::*;

// Message aux mots de détresse repéré sur le serveur : un lien, jamais son
// contenu. La cellule ouvre un dossier ou l'écarte ; effacé après 30 jours.
model! {
    WellbeingDistressSignal,
    table: "wellbeing_distress_signals",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        user_id: text [required],
        channel_id: text [required],
        message_id: text [required],
        created_at: timestamp [auto_now],
        handled_at: timestamp [nullable],
        handled_by_id: text [nullable],
        handled_by_name: text [nullable],
        // CASE | DISMISSED
        outcome: text [nullable],
        case_id: text [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "wellbeing_distress_signals_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, handled_at) as "wellbeing_distress_signals_guildId_handledAt_idx",
            (created_at) as "wellbeing_distress_signals_createdAt_idx",
        ],
    },
}
