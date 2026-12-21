use runique::prelude::*;

model! {
    ChannelLink,
    table: "channel_links",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        ChannelLinkDirection as "ChannelLinkDirection": [
            Bidirectional = "BIDIRECTIONAL",
            Unidirectional = "UNIDIRECTIONAL",
        ],
        ChannelLinkRelayMode as "ChannelLinkRelayMode": [
            Webhook = "WEBHOOK",
            Embed = "EMBED",
        ],
    },
    {
        // Source side
        source_guild_id: text [required],
        source_channel_id: text [required],

        // Target side
        target_guild_id: text [required],
        target_channel_id: text [required],

        direction: choice [enum(ChannelLinkDirection), default: "BIDIRECTIONAL"],

        // Relay configuration (per side)
        source_relay_mode: choice [enum(ChannelLinkRelayMode), default: "WEBHOOK"],
        target_relay_mode: choice [enum(ChannelLinkRelayMode), default: "WEBHOOK"],

        // Webhook IDs (created by the bot for relay)
        source_webhook_id: text [nullable],
        target_webhook_id: text [nullable],

        // Content filters
        relay_text: bool [default: true],
        relay_images: bool [default: true],
        relay_embeds: bool [default: false],
        relay_reactions: bool [default: false],
        relay_edits: bool [default: true],
        relay_deletes: bool [default: true],
        relay_threads: bool [default: false],
        relay_polls: bool [default: false],
        relay_pins: bool [default: true],

        // Auto-update channel topic with link info
        update_topic: bool [default: true],

        enabled: bool [default: true],

        created_by_user_id: text [required],
        created_by_guild_id: text [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via source_guild_id [cascade, cascade] as "channel_links_sourceGuildId_fkey",
        belongs_to: Guild via target_guild_id [cascade, cascade] as "channel_links_targetGuildId_fkey",
    },
    meta: {
        unique_together: [
            (source_guild_id, source_channel_id, target_guild_id, target_channel_id) as "channel_links_sourceGuildId_sourceChannelId_targetGuildId_t_key",
        ],
        indexes: [
            (source_guild_id, source_channel_id) as "channel_links_sourceGuildId_sourceChannelId_idx",
            (target_guild_id, target_channel_id) as "channel_links_targetGuildId_targetChannelId_idx",
            (enabled) as "channel_links_enabled_idx",
        ],
    },
}
