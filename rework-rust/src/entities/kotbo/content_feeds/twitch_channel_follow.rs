use runique::prelude::*;

model! {
    TwitchChannelFollow,
    table: "twitch_channel_follows",
    pk: id => Pk,
    {
        guild_id: text [required],
        streamer_name: text [required],
        streamer_id: text [nullable],

        discord_channel_id: text [nullable],
        mention: text [nullable],
        live_message: text [nullable],

        is_live: bool [default: false],
        last_stream_id: text [nullable],

        // Annonce du live en cours, réécrite en « Live terminé » une fois la coupure confirmée.
        live_message_id: text [nullable],
        live_channel_id: text [nullable],
        live_title: text [nullable],
        live_started_at: timestamp_tz [nullable],
        offline_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, streamer_name)],
    },
}
