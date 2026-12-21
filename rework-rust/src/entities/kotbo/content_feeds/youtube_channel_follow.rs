use runique::prelude::*;

model! {
    YoutubeChannelFollow,
    table: "youtube_channel_follows",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        channel_name: text [required],

        // Un seul salon de destination pour tous les types d'alertes
        discord_channel_id: text [nullable],
        // Un seul rôle/utilisateur à mentionner pour tous les types d'alertes
        mention: text [nullable],

        // Message personnalisé par type d'événement (variables [title] / [channel])
        live_message: text [nullable],
        video_message: text [nullable],
        short_message: text [nullable],

        last_live_id: text [nullable],
        last_video_id: text [nullable],
        last_short_id: text [nullable],
        // Derniers identifiants vus, tous types confondus : une vidéo revenue en tête du flux n'est pas réannoncée
        recent_video_ids: array(text) [nullable, default: []],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "youtube_channel_follows_guildId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, channel_id) as "youtube_channel_follows_guildId_channelId_key",
        ],
    },
}
