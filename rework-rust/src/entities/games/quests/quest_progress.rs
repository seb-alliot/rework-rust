use runique::prelude::*;

model! {
    QuestProgress,
    table: "quest_progress",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        QuestProgressStatus as "QuestProgressStatus": [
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

        claimed_at: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "quest_progress_guildId_fkey",
        belongs_to: QuestDefinition via quest_id [cascade, cascade] as "quest_progress_questId_fkey",
    },
    meta: {
        unique_together: [
            (guild_id, user_id, quest_id, date_key) as "quest_progress_guildId_userId_questId_dateKey_key",
        ],
        indexes: [
            (guild_id, user_id, status) as "quest_progress_guildId_userId_status_idx",
            (guild_id, date_key) as "quest_progress_guildId_dateKey_idx",
            (user_id, status) as "quest_progress_userId_status_idx",
        ],
    },
}
