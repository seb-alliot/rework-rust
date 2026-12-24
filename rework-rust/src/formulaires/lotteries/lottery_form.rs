//! The form of a lottery, on `/dashboard/{guild_id}/lotteries`: new, copied or saved.
//! `guild::lotteries::drafts` checks a draft, the bot an open lottery.

use crate::formulaires::shared::page_form::{
    Field, List,
    Sent::{Number, NumberIfAny, SeveralIfShown, Toggle, Words, WordsIfAny, WordsOrNull},
    page_form,
};

pub const OFFERS: &str = "offers";
pub const PRIZES: &str = "prizes";
pub const MOST_OFFERS: usize = 5;
pub const MOST_PRIZES: usize = 10;

const OFFER: &[Field] = &[
    ("kind", Words),
    ("tickets", Number),
    ("coins", NumberIfAny),
    ("itemId", WordsIfAny),
    ("quantity", NumberIfAny),
    ("label", WordsIfAny),
    ("button.emoji", Words),
    ("button.label", Words),
    ("button.style", Words),
];
const PRIZE: &[Field] = &[
    ("kind", Words),
    ("coins", NumberIfAny),
    ("itemId", WordsIfAny),
    ("quantity", NumberIfAny),
    ("roleId", WordsIfAny),
    ("label", WordsIfAny),
];

page_form!(
    /// Its offers and its prizes are saved with it: the bot takes each list whole, and
    /// refuses two offers that sell the same.
    LotteryForm,
    "lottery_form",
    &[
        ("title", Words),
        ("description", Words),
        ("endsAt", Words),
        // The end an open lottery has: the same is left out.
        ("shownEnd", Words),
        ("maxTickets", Number),
        ("maxTicketsPerMember", Number),
        ("channelId", WordsOrNull),
        ("requiredRoleIds", SeveralIfShown),
        ("wheelAnimation", Toggle),
        ("requestChannelId", WordsOrNull),
        ("appearance.embedColor", Words),
        ("appearance.imageUrl", Words),
        ("appearance.mineButton.emoji", Words),
        ("appearance.mineButton.label", Words),
        ("appearance.mineButton.style", Words),
    ],
    &[
        List {
            name: OFFERS,
            most: MOST_OFFERS,
            fields: OFFER,
            lists: &[],
        },
        List {
            name: PRIZES,
            most: MOST_PRIZES,
            fields: PRIZE,
            lists: &[],
        },
    ],
);
