use runique::prelude::*;

model! {
    ChannelLinkInvite,
    table: "channel_link_invites",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        ChannelLinkDirection as "ChannelLinkDirection": [
            Bidirectional = "BIDIRECTIONAL",
            Unidirectional = "UNIDIRECTIONAL",
        ],
        ChannelLinkMemberMode as "ChannelLinkMemberMode": [
            Both = "BOTH",
            SendOnly = "SEND_ONLY",
            ReceiveOnly = "RECEIVE_ONLY",
        ],
        ChannelLinkRelayMode as "ChannelLinkRelayMode": [
            Webhook = "WEBHOOK",
            Embed = "EMBED",
        ],
        ChannelLinkInviteStatus as "ChannelLinkInviteStatus": [
            Pending = "PENDING",
            Accepted = "ACCEPTED",
            Expired = "EXPIRED",
            Revoked = "REVOKED",
        ],
    },
    {
        code: text [required, unique],
        guild_id: text [required],
        channel_id: text [required],

        // Le pont que le code fait rejoindre. Une invitation sans groupe est une
        // invitation de l'ancien systeme de paires, conservee le temps de la recette.
        group_id: Pk [nullable],

        direction: choice [enum(ChannelLinkDirection), default: "BIDIRECTIONAL"],
        member_mode: choice [enum(ChannelLinkMemberMode), default: "BOTH"],
        relay_mode: choice [enum(ChannelLinkRelayMode), default: "WEBHOOK"],

        // Content filters preset
        relay_text: bool [default: true],
        relay_images: bool [default: true],
        relay_embeds: bool [default: false],
        relay_reactions: bool [default: false],
        relay_edits: bool [default: true],
        relay_deletes: bool [default: true],
        relay_threads: bool [default: false],
        relay_polls: bool [default: false],
        relay_pins: bool [default: true],

        status: choice [enum(ChannelLinkInviteStatus), default: "PENDING"],
        expires_at: timestamp [required],
        max_uses: int [default: 1],
        uses: int [default: 0],

        created_by_user_id: text [required],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "channel_link_invites_guildId_fkey",
        belongs_to: ChannelLinkGroup via group_id [cascade, cascade] as "channel_link_invites_groupId_fkey",
    },
    meta: {
        indexes: [
            (code, status) as "channel_link_invites_code_status_idx",
            (guild_id) as "channel_link_invites_guildId_idx",
            (expires_at) as "channel_link_invites_expiresAt_idx",
        ],
    },
}
