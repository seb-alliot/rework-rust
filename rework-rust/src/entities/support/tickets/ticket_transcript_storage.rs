use runique::prelude::*;

// Copy of the ticket transcripts into an S3 compatible bucket of the guild.
model! {
    TicketTranscriptStorage,
    table: "ticket_transcript_storages",
    columns: camelCase,
    pk: guild_id => Pk,
    {
        enabled: bool [default: false],
        // https://..., port 443, public address
        endpoint: text [required],
        region: text [default: "auto"],
        bucket: text [required],
        prefix: text [default: ""],
        access_key_id: text [required],
        // Encrypted, never sent back to the dashboard
        secret_key_enc: text [required],

        archived_count: int [default: 0],
        last_ok_at: timestamp [nullable],
        last_error_at: timestamp [nullable],
        last_error: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "ticket_transcript_storages_guildId_fkey",
    },
}
