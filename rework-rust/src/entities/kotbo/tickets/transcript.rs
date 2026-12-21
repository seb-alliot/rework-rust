use runique::prelude::*;

model! {
    Transcript,
    table: "transcripts",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        channel_name: text [required],
        // Page HTML complète des transcriptions historiques (`format` = "html").
        // Nulle pour les transcriptions JSON.
        html: text [nullable],
        // Transcription JSON (`format` = "json") : `TranscriptDataV1`, messages au
        // format de l'API Discord et noms figés à la capture.
        data: json_binary [nullable],
        // "html" (historique) ou "json". Permet de choisir le lecteur sans charger le contenu.
        format: text [default: "html"],
        // Nombre de messages, renseigné à la création (nul pour les anciennes).
        message_count: int [nullable],
        start_message_id: text [nullable],
        end_message_id: text [nullable],
        start_time: timestamp [nullable],
        end_time: timestamp [nullable],
        created_at: timestamp [auto_now],
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "transcripts_guildId_createdAt_idx",
        ],
    },
}
