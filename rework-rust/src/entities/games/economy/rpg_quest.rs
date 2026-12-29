use runique::prelude::*;

// Quête RPG d'un serveur.
//
// La fenêtre est une durée libre en heures, alignée sur l'époque : deux équipes courent
// ainsi la même horloge, sans quoi leurs résultats ne seraient pas comparables. Vingt-quatre
// heures tombent sur minuit UTC, six heures sur 00, 06, 12 et 18.
model! {
    RpgQuest,
    table: "rpg_quests",
    columns: camelCase,
    pk: id => Pk,
    enums: {
        RpgQuestObjective as "RpgQuestObjective": [
            MonsterKills = "MONSTER_KILLS",
            BossKills = "BOSS_KILLS",
            RaidAssaults = "RAID_ASSAULTS",
            RaidDamage = "RAID_DAMAGE",
            ItemsLooted = "ITEMS_LOOTED",
            FishCaught = "FISH_CAUGHT",
            ItemsCrafted = "ITEMS_CRAFTED",
            UpgradesSucceeded = "UPGRADES_SUCCEEDED",
            ShopPurchases = "SHOP_PURCHASES",
            BlackMarketPurchases = "BLACK_MARKET_PURCHASES",
            CoinsSpent = "COINS_SPENT",
            AdventuresCompleted = "ADVENTURES_COMPLETED",
            DailyClaims = "DAILY_CLAIMS",
            TowerFloors = "TOWER_FLOORS",
            TowerMonsterKills = "TOWER_MONSTER_KILLS",
            TowerBossKills = "TOWER_BOSS_KILLS",
            ArchipelagoCells = "ARCHIPELAGO_CELLS",
            ArchipelagoIslands = "ARCHIPELAGO_ISLANDS",
            ArchipelagoKrakenHits = "ARCHIPELAGO_KRAKEN_HITS",
            ArchipelagoFoes = "ARCHIPELAGO_FOES",
            ArchipelagoRaiders = "ARCHIPELAGO_RAIDERS",
            SendMessages = "SEND_MESSAGES",
            ReplyMessages = "REPLY_MESSAGES",
            VoiceMinutes = "VOICE_MINUTES",
            ReactMessages = "REACT_MESSAGES",
            CreateThreads = "CREATE_THREADS",
            GiveRep = "GIVE_REP",
            WinGame = "WIN_GAME",
            EarnCoins = "EARN_COINS",
            GiveawaysJoined = "GIVEAWAYS_JOINED",
            GiveawaysWon = "GIVEAWAYS_WON",
            LevelReached = "LEVEL_REACHED",
            XpEarned = "XP_EARNED",
            ActiveStreak = "ACTIVE_STREAK",
            ActiveDays = "ACTIVE_DAYS",
            Invites = "INVITES",
            TicketsOpened = "TICKETS_OPENED",
            SuggestionsSent = "SUGGESTIONS_SENT",
            QuestsCompleted = "QUESTS_COMPLETED",
        ],
        RpgQuestScope as "RpgQuestScope": [
            Member = "MEMBER",
            Team = "TEAM",
        ],
    },
    {
        guild_id: text [required],

        name: text [required],
        description: text [required],
        emoji: text [default: "📜"],

        objective: choice [enum(RpgQuestObjective), required],
        target: int [default: 10],

        scope: choice [enum(RpgQuestScope), default: "MEMBER"],
        // Portée TEAM uniquement : CLAN pour les clans du serveur, RPG_GUILD pour les guildes du jeu.
        team_mode: text [default: "CLAN"],

        // Portée MEMBER uniquement : une quête répétable repart à zéro dès qu'elle est payée et
        // peut l'être plusieurs fois dans la journée. Sinon elle ne paie qu'une fois par 24 h.
        repeatable: bool [default: false],

        window_hours: int [default: 24],

        reward_coins: int [default: 0],
        reward_xp: int [default: 0],
        // Portée TEAM et clans allumés uniquement : versés au clan de chaque participant.
        reward_clan_points: int [default: 0],

        enabled: bool [default: true],

        // Filtres appliqués à chaque action avant de la compter : salons, catégories, rôles,
        // contenu du message, jours et heures. `null` = toute action compte.
        conditions: json_binary [nullable],
        // Récompenses en plus des colonnes `reward*` : XP de niveau, rôle, objet, entrée de concours, message.
        rewards: json_binary [nullable],
        // Quête à terminer avant que celle-ci ne se mette à compter.
        prerequisite_quest_id: text [nullable],
        // Bornes de disponibilité : hors de cet intervalle, la quête ne compte rien.
        active_from: timestamp [nullable],
        active_until: timestamp [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_quests_guildId_fkey",
        has_many: RpgQuestProgress via quest_id as progress,
        has_many: RpgQuestTeamProgress via quest_id as teams,
    },
    meta: {
        unique_together: [
            (guild_id, name) as "rpg_quests_guildId_name_key",
        ],
        indexes: [
            (guild_id, enabled) as "rpg_quests_guildId_enabled_idx",
        ],
    },
}
