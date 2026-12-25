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

        // messages | ticket | logs. Originals never change: copies are edited.
        kind: text [default: "messages"],
        // Original this one is a copy of, always the root of the chain.
        source_id: text [nullable],
        title: text [nullable],
        // `TranscriptNotes` (@kotbo/shared)
        notes: json_binary [nullable],
        created_by_id: text [nullable],
        updated_at: timestamp [auto_now_update],
        // Raised by each change, for the ETag served.
        revision: int [default: 1],
        // Secret token of the public link /t/<token> (null = no link).
        share_token: text [nullable, unique],
        share_expires_at: timestamp [nullable],
        share_require_login: bool [default: false],
    },
    meta: {
        indexes: [
            (guild_id, created_at) as "transcripts_guildId_createdAt_idx",
            (guild_id, kind, created_at) as "transcripts_guildId_kind_createdAt_idx",
            (source_id) as "transcripts_sourceId_idx",
        ],
    },
}
