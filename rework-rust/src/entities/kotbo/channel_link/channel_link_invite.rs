use runique::prelude::*;

model! {
    ChannelLinkInvite,
    table: "channel_link_invites",
    pk: id => Pk,
    enums: {
        ChannelLinkInviteChannelLinkDirection: [
            Bidirectional = "BIDIRECTIONAL",
            Unidirectional = "UNIDIRECTIONAL",
        ],
        ChannelLinkInviteChannelLinkMemberMode: [
            Both = "BOTH",
            SendOnly = "SEND_ONLY",
            ReceiveOnly = "RECEIVE_ONLY",
        ],
        ChannelLinkInviteChannelLinkRelayMode: [
            Webhook = "WEBHOOK",
            Embed = "EMBED",
        ],
        ChannelLinkInviteStatus: [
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

        direction: choice [enum(ChannelLinkInviteChannelLinkDirection), default: "BIDIRECTIONAL"],
        member_mode: choice [enum(ChannelLinkInviteChannelLinkMemberMode), default: "BOTH"],
        relay_mode: choice [enum(ChannelLinkInviteChannelLinkRelayMode), default: "WEBHOOK"],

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
        expires_at: timestamp_tz [required],
        max_uses: int [default: 1],
        uses: int [default: 0],

        created_by_user_id: text [required],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: ChannelLinkGroup via group_id [cascade],
    },
    meta: {
        indexes: [
            (code, status),
            (guild_id),
            (expires_at),
        ],
    },
}
