use runique::prelude::*;

model! {
    QuestProgress,
    table: "quest_progress",
    pk: id => Pk,
    enums: {
        QuestProgressStatus: [
            InProgress = "IN_PROGRESS",
            Completed = "COMPLETED",
            Claimed = "CLAIMED",
            Expired = "EXPIRED",
        ],
    },
    {
        guild_id: text [required],
        user_id: text [required],
        quest_id: Pk [required],
        // YYYY-MM-DD (pour daily) ou YYYY-Www (pour weekly)
        date_key: text [required],

        current: int [default: 0],
        target: int [required],
        status: choice [enum(QuestProgressStatus), default: "IN_PROGRESS"],

        claimed_at: timestamp_tz [nullable],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: QuestDefinition via quest_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, user_id, quest_id, date_key)],
        indexes: [
            (guild_id, user_id, status),
            (guild_id, date_key),
            (user_id, status),
        ],
    },
}
