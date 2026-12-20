use runique::prelude::*;

model! {
    QuestDefinition,
    table: "quest_definitions",
    pk: id => Pk,
    enums: {
        QuestType: [
            SendMessages = "SEND_MESSAGES",
            VoiceMinutes = "VOICE_MINUTES",
            ReactMessages = "REACT_MESSAGES",
            WinGame = "WIN_GAME",
            EarnCoins = "EARN_COINS",
            GiveRep = "GIVE_REP",
            CreateThreads = "CREATE_THREADS",
            ReplyMessages = "REPLY_MESSAGES",
        ],
        QuestFrequency: [
            Daily = "DAILY",
            Weekly = "WEEKLY",
        ],
    },
    {
        guild_id: text [required],
        name: text [required],
        description: text [required],

        kind: choice [enum(QuestType), required],
        frequency: choice [enum(QuestFrequency), default: "DAILY"],

        // Objectif
        // ex: 50 messages, 30 minutes, etc.
        target: int [default: 1],
        // Conditions avancées optionnelles (salons, rôles, mots-clés, longueur min, règle personnalisée)
        conditions: json [nullable],

        // Récompenses
        reward_coins: int [default: 0],
        reward_xp: int [default: 0],

        // Activation
        enabled: bool [default: true],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        has_many: QuestProgress via quest_id as progress,
    },
    meta: {
        indexes: [
            (guild_id, enabled),
            (guild_id, frequency),
        ],
    },
}
