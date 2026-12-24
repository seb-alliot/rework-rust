//! The form of a quest, on `/dashboard/{guild_id}/quests`: new, from a template or
//! saved. `guild::quests` reads it, and keeps the limits.

use crate::formulaires::shared::page_form::{
    List,
    Sent::{Number, NumberIfAny, Several, Toggle, Words, WordsIfAny, WordsOrNull},
    page_form,
};

pub const REWARDS: &str = "rewards";
/// The eight a quest keeps, after the experience, always in the form.
pub const MOST_REWARDS: usize = 9;

page_form!(
    /// Its rewards are saved with it: the bot takes the list whole.
    QuestForm,
    "quest_form",
    &[
        ("name", Words),
        ("description", Words),
        ("objective", Words),
        ("target", Number),
        ("windowHours", Number),
        ("repeatable", Toggle),
        ("conditions.channelIds", Several),
        ("conditions.excludeChannelIds", Several),
        ("conditions.categoryIds", Several),
        ("conditions.roleIds", Several),
        ("conditions.excludeRoleIds", Several),
        ("conditions.minLength", NumberIfAny),
        ("conditions.keyword", Words),
        ("conditions.requireAttachment", Toggle),
        ("conditions.requireLink", Toggle),
        ("conditions.requireMention", Toggle),
        ("conditions.weekdays", Several),
        ("conditions.hourFrom", NumberIfAny),
        ("conditions.hourTo", NumberIfAny),
        ("prerequisiteQuestId", WordsOrNull),
        ("activeFrom", WordsOrNull),
        ("activeUntil", WordsOrNull),
        ("rewardCoins", Number),
        ("rewardXp", Number),
    ],
    &[List {
        name: REWARDS,
        most: MOST_REWARDS,
        fields: &[
            ("type", Words),
            ("amount", NumberIfAny),
            ("roleId", WordsIfAny),
            ("durationHours", NumberIfAny),
            ("itemId", WordsIfAny),
            ("quantity", NumberIfAny),
            ("giveawayId", WordsIfAny),
            ("content", Words),
            ("channelId", WordsIfAny),
        ],
        lists: &[],
    }],
);
