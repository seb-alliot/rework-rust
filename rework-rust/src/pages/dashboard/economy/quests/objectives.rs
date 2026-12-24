//! What a quest asks for, and the quests ready to use.
use pages_core::dashboard::shared::writing::translated_texts::text;

/// The objectives by theme, each with its text.
pub const OBJECTIVES: [(&str, &[(&str, &str)]); 5] = [
    (
        "quz_group_activity",
        &[
            ("SEND_MESSAGES", "que_type_send_messages"),
            ("REPLY_MESSAGES", "que_type_reply_messages"),
            ("VOICE_MINUTES", "que_type_voice_minutes"),
            ("REACT_MESSAGES", "que_type_react_messages"),
            ("CREATE_THREADS", "que_type_create_threads"),
            ("GIVE_REP", "que_type_give_rep"),
            ("WIN_GAME", "que_type_win_game"),
            ("EARN_COINS", "que_type_earn_coins"),
        ],
    ),
    (
        "quz_group_progress",
        &[
            ("GIVEAWAYS_JOINED", "quz_obj_GIVEAWAYS_JOINED"),
            ("GIVEAWAYS_WON", "quz_obj_GIVEAWAYS_WON"),
            ("LEVEL_REACHED", "quz_obj_LEVEL_REACHED"),
            ("XP_EARNED", "quz_obj_XP_EARNED"),
            ("ACTIVE_STREAK", "quz_obj_ACTIVE_STREAK"),
            ("ACTIVE_DAYS", "quz_obj_ACTIVE_DAYS"),
        ],
    ),
    (
        "quz_group_community",
        &[
            ("INVITES", "quz_obj_INVITES"),
            ("TICKETS_OPENED", "quz_obj_TICKETS_OPENED"),
            ("SUGGESTIONS_SENT", "quz_obj_SUGGESTIONS_SENT"),
        ],
    ),
    (
        "quz_group_meta",
        &[("QUESTS_COMPLETED", "quz_obj_QUESTS_COMPLETED")],
    ),
    (
        "quz_group_rpg",
        &[
            ("MONSTER_KILLS", "eco_quest_obj_monsters"),
            ("BOSS_KILLS", "eco_quest_obj_bosses"),
            ("RAID_ASSAULTS", "eco_quest_obj_raid_assaults"),
            ("RAID_DAMAGE", "eco_quest_obj_raid_damage"),
            ("ITEMS_LOOTED", "eco_quest_obj_items"),
            ("FISH_CAUGHT", "eco_quest_obj_fish"),
            ("ITEMS_CRAFTED", "eco_quest_obj_crafted"),
            ("UPGRADES_SUCCEEDED", "eco_quest_obj_upgrades"),
            ("SHOP_PURCHASES", "eco_quest_obj_shop"),
            ("BLACK_MARKET_PURCHASES", "eco_quest_obj_black_market"),
            ("COINS_SPENT", "eco_quest_obj_coins_spent"),
            ("ADVENTURES_COMPLETED", "eco_quest_obj_adventures"),
            ("DAILY_CLAIMS", "eco_quest_obj_daily"),
            ("TOWER_FLOORS", "eco_quest_obj_tower_floors"),
            ("TOWER_MONSTER_KILLS", "eco_quest_obj_tower_monsters"),
            ("TOWER_BOSS_KILLS", "eco_quest_obj_tower_bosses"),
        ],
    ),
];

pub fn name_of(objective: &str) -> String {
    OBJECTIVES
        .iter()
        .flat_map(|(_, objectives)| *objectives)
        .find(|(key, _)| *key == objective)
        .map_or_else(|| objective.to_string(), |(_, name)| text(name))
}

/// A quest to start from; its key is in the address (`?new=chatter`).
pub struct Template {
    pub key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub objective: &'static str,
    pub target: i64,
    pub hours: i64,
    pub coins: i64,
    pub level_xp: i64,
}

const DAY: i64 = 24;
const WEEK: i64 = 7 * DAY;

pub const TEMPLATES: [Template; 8] = [
    Template {
        key: "chatter",
        name: "que_tpl_chatter_name",
        description: "que_tpl_chatter_desc",
        icon: "message-square",
        objective: "SEND_MESSAGES",
        target: 50,
        hours: DAY,
        coins: 100,
        level_xp: 50,
    },
    Template {
        key: "vocalist",
        name: "que_tpl_vocalist_name",
        description: "que_tpl_vocalist_desc",
        icon: "mic",
        objective: "VOICE_MINUTES",
        target: 30,
        hours: DAY,
        coins: 75,
        level_xp: 40,
    },
    Template {
        key: "reactor",
        name: "que_tpl_reactor_name",
        description: "que_tpl_reactor_desc",
        icon: "heart",
        objective: "REACT_MESSAGES",
        target: 20,
        hours: DAY,
        coins: 50,
        level_xp: 25,
    },
    Template {
        key: "giveaway",
        name: "quz_tpl_giveaway_name",
        description: "quz_tpl_giveaway_desc",
        icon: "gift",
        objective: "GIVEAWAYS_JOINED",
        target: 3,
        hours: WEEK,
        coins: 100,
        level_xp: 50,
    },
    Template {
        key: "level",
        name: "quz_tpl_level_name",
        description: "quz_tpl_level_desc",
        icon: "trending-up",
        objective: "LEVEL_REACHED",
        target: 10,
        hours: WEEK,
        coins: 200,
        level_xp: 0,
    },
    Template {
        key: "streak",
        name: "quz_tpl_streak_name",
        description: "quz_tpl_streak_desc",
        icon: "flame",
        objective: "ACTIVE_STREAK",
        target: 7,
        hours: WEEK,
        coins: 250,
        level_xp: 100,
    },
    Template {
        key: "invite",
        name: "quz_tpl_invite_name",
        description: "quz_tpl_invite_desc",
        icon: "users",
        objective: "INVITES",
        target: 3,
        hours: WEEK,
        coins: 200,
        level_xp: 100,
    },
    Template {
        key: "bonus",
        name: "quz_tpl_bonus_name",
        description: "quz_tpl_bonus_desc",
        icon: "star",
        objective: "QUESTS_COMPLETED",
        target: 3,
        hours: DAY,
        coins: 150,
        level_xp: 75,
    },
];
