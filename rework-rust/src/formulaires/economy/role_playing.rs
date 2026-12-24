//! The forms of the game, on `/dashboard/{guild_id}/rpg` and its tabs. `kept` is what
//! the page knows of a thing and its form has no field for, or has one that is turned
//! off: what is sent goes over it.

use crate::formulaires::shared::page_form::{
    List,
    Sent::{
        Json, JsonFile, Number, Percent, Several, SeveralIfShown, Toggle, ToggleIfShown, Words,
        WordsOrNull,
    },
    page_form,
};

/// The lists of lines, which the bot takes whole.
pub const MATERIALS: &str = "ingredients";
pub const LOOT: &str = "drops";
pub const FLOORS: &str = "floors";
pub const CHOICES: &str = "choices";
pub const UPGRADES: &str = "upgrades";
/// The bot's own limits.
pub const MOST_MATERIALS: usize = 6;
pub const MOST_LOOT: usize = 8;
pub const MOST_FLOORS: usize = 10;
pub const MOST_CHOICES: usize = 5;
pub const MOST_UPGRADES: usize = 10;

pub const KEPT: &str = "kept";

page_form!(
    /// What an item is made of.
    RecipeDetails,
    "recipe_details",
    &[
        (KEPT, Json),
        ("resultItemId", Words),
        ("coinCost", Number),
        ("levelRequired", Number),
    ],
    &[List {
        name: MATERIALS,
        most: MOST_MATERIALS,
        fields: &[("itemName", Words), ("quantity", Number)],
        lists: &[],
    }],
);

page_form!(
    /// A creature of the bestiary.
    CreatureDetails,
    "creature_details",
    &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("level", Number),
        ("health", Number),
        ("attack", Number),
        ("defense", Number),
        ("speed", Number),
        ("xpReward", Number),
        ("coinReward", Number),
        ("isBoss", Toggle),
        ("bossRespawnHours", Number),
        ("clanPoints", Number),
        ("winTitleId", WordsOrNull),
        ("enabled", Toggle),
        ("firstKillCoinReward", Number),
        ("firstKillXpReward", Number),
        ("firstKillClanPoints", Number),
        ("firstKillItemName", WordsOrNull),
        ("firstKillRoleId", WordsOrNull),
        ("firstKillTitleId", WordsOrNull),
    ],
    &[List {
        name: LOOT,
        most: MOST_LOOT,
        fields: &[
            ("emoji", Words),
            ("itemName", Words),
            ("chance", Percent),
            ("coinBonus", Number),
        ],
        lists: &[],
    }],
);

page_form!(
    /// The creatures of a file, as the export writes them.
    BestiaryFile,
    "bestiary_file",
    &[("bestiary", JsonFile)],
);

page_form!(
    /// Bosses fought in a row. The route reads their names alone.
    DungeonDetails,
    "dungeon_details",
    &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("levelRequired", Number),
        ("energyCost", Number),
        ("cooldownHours", Number),
        ("enabled", Toggle),
        ("completionCoins", Number),
        ("completionXp", Number),
        ("completionItemName", WordsOrNull),
        ("completionTitleId", WordsOrNull),
        ("completionRoleId", WordsOrNull),
        ("firstClearCoins", Number),
        ("firstClearXp", Number),
        ("firstClearItemName", WordsOrNull),
        ("firstClearTitleId", WordsOrNull),
        ("firstClearRoleId", WordsOrNull),
    ],
    &[List {
        name: FLOORS,
        most: MOST_FLOORS,
        fields: &[("bossName", Words)],
        lists: &[],
    }],
);

page_form!(
    /// A species that bites.
    FishDetails,
    "fish_details",
    &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("rarity", Words),
        ("value", Number),
        ("xp", Number),
        ("enabled", Toggle),
    ],
);

page_form!(
    /// What a filled series of the fishing book gives.
    BookRewardDetails,
    "book_reward_details",
    &[
        ("coinReward", Number),
        ("xpReward", Number),
        ("clanPoints", Number),
        ("itemName", WordsOrNull),
        ("titleId", WordsOrNull),
        ("roleId", WordsOrNull),
    ],
);

page_form!(
    /// What the players, or their teams, reach to be rewarded.
    GameQuestDetails,
    "game_quest_details",
    &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("scope", Words),
        ("teamMode", Words),
        ("objective", Words),
        ("target", Number),
        ("windowHours", Number),
        ("rewardXp", Number),
        ("rewardCoins", Number),
        ("rewardClanPoints", Number),
        ("repeatable", ToggleIfShown),
        ("enabled", Toggle),
    ],
);

page_form!(
    /// A title, and what wearing it adds.
    TitleDetails,
    "title_details",
    &[
        (KEPT, Json),
        ("name", Words),
        ("color", Words),
        ("description", Words),
        ("attackBonus", Number),
        ("defenseBonus", Number),
        ("speedBonus", Number),
        ("healthBonus", Number),
        ("critBonus", Number),
    ],
);

page_form!(
    /// The player a title is given to.
    TitleGift,
    "title_gift",
    &[("userId", Words)],
);

page_form!(
    /// What happens at the end of a journey.
    AdventureDetails,
    "adventure_details",
    &[
        (KEPT, Json),
        ("emoji", Words),
        ("title", Words),
        ("description", Words),
    ],
    &[List {
        name: CHOICES,
        most: MOST_CHOICES,
        fields: &[
            ("text", Words),
            ("hpEffect", Number),
            ("coinEffect", Number),
            ("xpEffect", Number),
            ("minLevel", Number),
            ("titleId", Words),
        ],
        lists: &[],
    }],
);

page_form!(
    /// A guild its players founded, put right.
    PlayerGuildDetails,
    "player_guild_details",
    &[
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("treasury", Number),
        ("ownerId", Words),
    ],
);

page_form!(
    /// A boss a raid may draw. Its spells are sent in the order of the page.
    RaidBossDetails,
    "raid_boss_details",
    &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("level", Number),
        ("attack", Number),
        ("defense", Number),
        ("speed", Number),
        ("enabled", Toggle),
        ("spellIds", Several),
    ],
);

page_form!(
    /// When the raid opens, how hard it is, what it gives and where it is told.
    RaidRules,
    "raid_rules",
    &[
        ("raidEnabled", Toggle),
        ("raidTeamMode", Words),
        ("raidAutoSchedule", ToggleIfShown),
        ("raidWeekday", Number),
        ("raidHour", Number),
        ("raidDurationHours", Number),
        ("raidBossName", Words),
        ("raidHealthPerMember", Number),
        ("raidAssaultsPerMember", Number),
        ("raidBoughtAssaultsMax", Number),
        ("raidHealthFloor", Number),
        ("raidHealthCap", Number),
        ("raidEnergyCost", Number),
        ("raidXpReward", Number),
        ("raidCoinReward", Number),
        ("raidClanPoints", Number),
        ("raidConsolationShare", Number),
        ("raidAnnounce", Words),
        ("raidChannelId", Words),
        ("raidRoleId", Words),
    ],
);

page_form!(
    /// The settings of both towers. Each part of the page is one of these forms, which
    /// holds its own fields alone: those of the clans start with `clan.`.
    TowerSettings,
    "tower_settings",
    &[
        ("enabled", ToggleIfShown),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("dailyEnabled", ToggleIfShown),
        ("entryMode", Words),
        ("inheritCapPercent", Number),
        ("titleCapPercent", Number),
        ("floorGrowthPercent", Number),
        ("blessingEvery", Number),
        ("maxBlessings", Number),
        ("idleTimeoutMinutes", Number),
        ("floorsAfter", Words),
        ("generatedFog", ToggleIfShown),
        ("announceChannelId", WordsOrNull),
        ("currencyEmoji", Words),
        ("currencyName", Words),
        ("shardsPerFloor", Number),
        ("deathShardPercent", Number),
        ("shardsPerRoom", Number),
        ("leaveShardPercent", Number),
        ("weeklyShardCap", Number),
        ("skillPrice", Number),
        ("merchant.offers", SeveralIfShown),
        ("merchant.potionPrice", Number),
        ("merchant.potionPricePerFloor", Number),
        ("merchant.healPrice", Number),
        ("merchant.healPricePerFloor", Number),
        ("merchant.healPercent", Number),
        ("merchant.gearPrice", Number),
        ("merchant.gearPricePerFloor", Number),
        ("merchant.potionHealPercent", Number),
        ("clan.enabled", ToggleIfShown),
        ("clan.name", Words),
        ("clan.announceChannelId", WordsOrNull),
        ("clan.weekday", Number),
        ("clan.hour", Number),
        ("clan.durationHours", Number),
        ("clan.floorsAfter", Words),
        ("clan.generatedFog", ToggleIfShown),
        ("clan.pointsPerFloor", Number),
        ("clan.podiumPoints", SeveralIfShown),
        ("clan.milestones", SeveralIfShown),
    ],
    &[List {
        name: UPGRADES,
        most: MOST_UPGRADES,
        fields: &[
            ("id", Words),
            ("enabled", Toggle),
            ("effect", Words),
            ("perLevel", Number),
            ("maxLevel", Number),
            ("baseCost", Number),
            ("costGrowthPercent", Number),
            ("emoji", Words),
            ("name", Words),
            ("description", Words),
        ],
        lists: &[],
    }],
);

page_form!(
    /// What the shop of the tower sells, or what one of its floors gives.
    TowerRewardDetails,
    "tower_reward_details",
    &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("price", Number),
        ("floor", Number),
        ("shards", Number),
        ("repeatable", ToggleIfShown),
        ("maxPurchases", Number),
        ("limitPeriod", Words),
        ("coins", Number),
        ("xp", Number),
        ("itemName", WordsOrNull),
        ("titleId", WordsOrNull),
        ("roleId", WordsOrNull),
        ("clanPoints", Number),
        ("stat", WordsOrNull),
        ("statAmount", Number),
        ("maxEnergy", Number),
        ("reclassVouchers", Number),
        ("enabled", Toggle),
    ],
);

page_form!(
    /// Starts the board of the tower again.
    TowerSeason,
    "tower_season",
    &[("resetMilestones", Toggle)],
);

page_form!(
    /// Whether the clans earn points in the game.
    ClanBridge,
    "clan_bridge",
    &[("clanPointsFromRpg", Toggle)],
);
