use runique::prelude::*;

// Événement serveur multipliant les gains de RP sur une fenêtre de temps.
model! {
    RankedEvent,
    table: "ranked_events",
    pk: id => Pk,
    enums: {
        RankedEventStatus: [
            Scheduled = "SCHEDULED",
            Running = "RUNNING",
            Ended = "ENDED",
            Cancelled = "CANCELLED",
        ],
    },
    {
        guild_id: text [required],

        // 'MESSAGE_RUSH' | 'REACTION_STORM' | 'VOCAL_TIME' | 'CUSTOM'
        kind: text [required],
        name: text [required],

        multiplier: float [default: 2.0],

        starts_at: timestamp_tz [required],
        ends_at: timestamp_tz [required],

        status: choice [enum(RankedEventStatus), default: "SCHEDULED"],

        announce_channel_id: text [nullable],
        announce_message_id: text [nullable],
        created_by: text [nullable],

        // RP distribués grâce au multiplicateur, pour le bilan de fin d'événement.
        bonus_rp_granted: int [default: 0],
        participants: int [default: 0],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        indexes: [(guild_id, status, starts_at)],
    },
}
