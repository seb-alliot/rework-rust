//! The themes of the rules, and what their notches set (`rpgRuleScales.ts`).

use super::Theme;

const PERCENTS: [i32; 5] = [50, 75, 100, 150, 200];
const BONUS_CAPS: [i32; 5] = [25, 35, 50, 75, 100];

const FISH_HINT: &str = "eco_rules_fish_weight_hint";
const CAP_HINT: &str = "eco_rules_village_cap_hint";

/// In the order of the page.
pub(super) const THEMES: [Theme; 8] = [
    Theme {
        id: "arena",
        icon: "swords",
        title: "eco_rules_arena_title",
        switch: Some((
            "arenaEnabled",
            "eco_rules_arena_toggle",
            "eco_rules_arena_toggle_desc",
        )),
        scales: &[(
            "eco_rules_scale_duel_pace",
            &[
                ("arenaEnergyCost", [40, 30, 20, 10, 0]),
                ("arenaCooldownMin", [30, 15, 5, 2, 0]),
            ],
        )],
        fields: &[
            (
                "arenaMinLevel",
                "eco_rules_arena_level",
                "eco_rules_arena_level_hint",
            ),
            (
                "arenaEnergyCost",
                "eco_rules_arena_energy",
                "eco_rules_arena_energy_hint",
            ),
            (
                "arenaCooldownMin",
                "eco_rules_arena_cd",
                "eco_rules_arena_cd_hint",
            ),
        ],
        preview: "",
        is_folded: false,
    },
    Theme {
        id: "campaign",
        icon: "scroll",
        title: "eco_rules_campaign_title",
        switch: Some((
            "campaignEnabled",
            "eco_rules_campaign_toggle",
            "eco_rules_campaign_toggle_desc",
        )),
        scales: &[
            (
                "eco_rules_scale_campaign_rewards",
                &[("campaignRewardPct", PERCENTS)],
            ),
            (
                "eco_rules_scale_campaign_goals",
                &[("campaignTargetPct", PERCENTS)],
            ),
        ],
        fields: &[
            (
                "campaignRewardPct",
                "eco_rules_campaign_reward",
                "eco_rules_campaign_reward_hint",
            ),
            (
                "campaignTargetPct",
                "eco_rules_campaign_target",
                "eco_rules_campaign_target_hint",
            ),
        ],
        preview: "",
        is_folded: false,
    },
    Theme {
        id: "village",
        icon: "home",
        title: "eco_rules_village_title",
        switch: Some((
            "villageEnabled",
            "eco_rules_village_toggle",
            "eco_rules_village_toggle_desc",
        )),
        scales: &[
            (
                "eco_rules_scale_village_cost",
                &[("guildBuildingCostPct", PERCENTS)],
            ),
            (
                "eco_rules_scale_village_caps",
                &[
                    ("guildShopDiscountCapPct", [15, 20, 30, 40, 50]),
                    ("guildForgeSuccessCapPct", [5, 10, 15, 20, 30]),
                    ("guildXpBonusCapPct", BONUS_CAPS),
                    ("guildCoinBonusCapPct", BONUS_CAPS),
                ],
            ),
        ],
        fields: &[
            (
                "guildBuildingCostPct",
                "eco_rules_village_cost",
                "eco_rules_village_cost_hint",
            ),
            (
                "guildShopDiscountCapPct",
                "eco_rules_village_shop_cap",
                CAP_HINT,
            ),
            (
                "guildForgeSuccessCapPct",
                "eco_rules_village_forge_cap",
                CAP_HINT,
            ),
            ("guildXpBonusCapPct", "eco_rules_village_xp_cap", CAP_HINT),
            (
                "guildCoinBonusCapPct",
                "eco_rules_village_coin_cap",
                CAP_HINT,
            ),
        ],
        preview: "",
        is_folded: false,
    },
    Theme {
        id: "daily",
        icon: "gift",
        title: "eco_rules_daily_title",
        switch: None,
        scales: &[
            (
                "eco_rules_scale_streak",
                &[
                    ("dailyStreakEarlyStepPct", [5, 8, 10, 15, 20]),
                    ("dailyStreakEarlyDays", [3, 4, 5, 7, 10]),
                    ("dailyStreakLateStepPct", [0, 1, 1, 2, 3]),
                    ("dailyStreakMaxBonusPct", [25, 50, 100, 150, 200]),
                ],
            ),
            (
                "eco_rules_scale_first_win",
                &[("firstWinBonusPct", [0, 25, 50, 75, 100])],
            ),
        ],
        fields: &[
            (
                "dailyStreakEarlyStepPct",
                "eco_rules_streak_early_step",
                "eco_rules_streak_early_step_hint",
            ),
            (
                "dailyStreakEarlyDays",
                "eco_rules_streak_early_days",
                "eco_rules_streak_early_days_hint",
            ),
            (
                "dailyStreakLateStepPct",
                "eco_rules_streak_late_step",
                "eco_rules_streak_late_step_hint",
            ),
            (
                "dailyStreakMaxBonusPct",
                "eco_rules_streak_max",
                "eco_rules_streak_max_hint",
            ),
            (
                "firstWinBonusPct",
                "eco_rules_first_win",
                "eco_rules_first_win_hint",
            ),
        ],
        preview: "streak",
        is_folded: false,
    },
    Theme {
        id: "dungeons",
        icon: "door-open",
        title: "eco_rules_dungeons_title",
        switch: None,
        scales: &[
            (
                "eco_rules_scale_dungeon_timeout",
                &[("dungeonIdleTimeoutMin", [15, 30, 60, 120, 240])],
            ),
            (
                "eco_rules_scale_raid_share",
                &[("raidEqualSharePct", [0, 15, 30, 50, 75])],
            ),
        ],
        fields: &[
            (
                "dungeonIdleTimeoutMin",
                "eco_rules_dungeon_idle",
                "eco_rules_dungeon_idle_hint",
            ),
            (
                "dungeonsPerGuildMax",
                "eco_rules_dungeons_max",
                "eco_rules_dungeons_max_hint",
            ),
            (
                "raidEqualSharePct",
                "eco_rules_raid_equal",
                "eco_rules_raid_equal_hint",
            ),
        ],
        preview: "",
        is_folded: false,
    },
    Theme {
        id: "fishing",
        icon: "fish",
        title: "eco_rules_fishing_title",
        switch: None,
        scales: &[(
            "eco_rules_scale_rare_catches",
            &[
                ("fishWeightCommon", [120, 90, 60, 45, 30]),
                ("fishWeightUncommon", [40, 30, 25, 25, 25]),
                ("fishWeightRare", [10, 12, 10, 15, 20]),
                ("fishWeightEpic", [3, 4, 4, 8, 15]),
                ("fishWeightLegendary", [1, 1, 1, 3, 8]),
            ],
        )],
        fields: &[
            ("fishWeightCommon", "eco_rules_fish_common", FISH_HINT),
            ("fishWeightUncommon", "eco_rules_fish_uncommon", FISH_HINT),
            ("fishWeightRare", "eco_rules_fish_rare", FISH_HINT),
            ("fishWeightEpic", "eco_rules_fish_epic", FISH_HINT),
            ("fishWeightLegendary", "eco_rules_fish_legendary", FISH_HINT),
        ],
        preview: "fishing",
        is_folded: false,
    },
    Theme {
        id: "costs",
        icon: "coins",
        title: "eco_rules_costs_title",
        switch: None,
        scales: &[(
            "eco_rules_scale_service_prices",
            &[
                ("reclassCost", [625, 1_250, 2_500, 5_000, 10_000]),
                ("respecCost", [375, 750, 1_500, 3_000, 6_000]),
                ("disenchantCost", [200, 375, 750, 1_500, 3_000]),
            ],
        )],
        fields: &[
            ("reclassCost", "eco_rules_reclass", "eco_rules_reclass_hint"),
            ("respecCost", "eco_rules_respec", "eco_rules_respec_hint"),
            (
                "disenchantCost",
                "eco_rules_disenchant",
                "eco_rules_disenchant_hint",
            ),
        ],
        preview: "",
        is_folded: true,
    },
    Theme {
        id: "progression",
        icon: "trending-up",
        title: "eco_rules_progression_title",
        switch: None,
        scales: &[(
            "eco_rules_scale_stat_points",
            &[("statPointsPerLevel", [1, 2, 3, 4, 5])],
        )],
        fields: &[
            (
                "classUnlockLevel",
                "eco_rules_class_level",
                "eco_rules_class_level_hint",
            ),
            (
                "statPointsPerLevel",
                "eco_rules_stat_points",
                "eco_rules_stat_points_hint",
            ),
        ],
        preview: "",
        is_folded: true,
    },
];
