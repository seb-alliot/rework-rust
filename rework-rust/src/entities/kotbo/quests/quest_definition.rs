use runique::prelude::*;

model! {
    QuestDefinition,
    table: "quest_definitions",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        QuestType as "QuestType": [
            SendMessages = "SEND_MESSAGES",
            VoiceMinutes = "VOICE_MINUTES",
            ReactMessages = "REACT_MESSAGES",
            WinGame = "WIN_GAME",
            EarnCoins = "EARN_COINS",
            GiveRep = "GIVE_REP",
            CreateThreads = "CREATE_THREADS",
            ReplyMessages = "REPLY_MESSAGES",
        ],
        QuestFrequency as "QuestFrequency": [
            Daily = "DAILY",
            Weekly = "WEEKLY",
        ],
    },
    {
        guild_id: text [required],
        name: text [required],
        description: text [required],

        kind: choice [enum(QuestType), required, column: "type"],
        frequency: choice [enum(QuestFrequency), default: "DAILY"],

        // Objectif
        // ex: 50 messages, 30 minutes, etc.
        target: int [default: 1],
        // Conditions avancées optionnelles (salons, rôles, mots-clés, longueur min, règle personnalisée)
        conditions: json_binary [nullable],

        // Récompenses
        reward_coins: int [default: 0],
        reward_xp: int [default: 0],

        // Activation
        enabled: bool [default: true],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "quest_definitions_guildId_fkey",
        has_many: QuestProgress via quest_id as progress,
    },
    meta: {
        indexes: [
            (guild_id, enabled) as "quest_definitions_guildId_enabled_idx",
            (guild_id, frequency) as "quest_definitions_guildId_frequency_idx",
        ],
    },
}
