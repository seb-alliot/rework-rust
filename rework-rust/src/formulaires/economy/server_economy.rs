//! What the page `/dashboard/{guild_id}/economy` sends, a part of it at a time. The
//! limits and the refusals are those of the routes of `guild::economy`.

use crate::formulaires::shared::page_form::{
    Sent::{Number, Picture, Several, SeveralIfShown, Toggle, ToggleIfShown, Words, WordsOrNull},
    page_form,
};

page_form!(
    /// The currency, what earns it and its limits; the channels of the game and the
    /// gambling games, which have routes of their own.
    CurrencyRules,
    "currency_rules",
    &[
        ("rpgEnabled", Toggle),
        ("shopEnabled", Toggle),
        ("guildsEnabled", Toggle),
        ("channelIds", SeveralIfShown),
        ("currencyName", Words),
        ("currencyEmoji", Words),
        ("currencyIcon", Picture),
        ("adventureCooldownMin", Number),
        ("maxEnergy", Number),
        ("energyRecoveryPerHour", Number),
        ("dailyRewardMin", Number),
        ("dailyRewardMax", Number),
        ("dailyCooldownHour", Number),
        ("workRewardMin", Number),
        ("workRewardMax", Number),
        ("workLevelBonus", Number),
        ("workXpReward", Number),
        ("workCooldownMin", Number),
        ("games.dice", ToggleIfShown),
        ("games.roulette", ToggleIfShown),
        ("games.rps", ToggleIfShown),
        ("games.guess", ToggleIfShown),
        ("maxBetAmount", Number),
        ("maxDailyBets", Number),
        ("maxTransferAmount", Number),
        ("transferCooldownMin", Number),
        ("marketplaceTaxPercent", Number),
        ("fightCooldownSec", Number),
        ("bossCooldownMin", Number),
        ("huntEnergyPercent", Number),
        ("huntCooldownPercent", Number),
        ("firstKillAnnounce", Words),
        ("firstKillChannelId", Words),
    ],
);

page_form!(
    /// The shop that opens when no one expects it.
    BlackMarketRules,
    "black_market_rules",
    &[
        ("blackMarketEnabled", ToggleIfShown),
        ("blackMarketIntervalDays", Number),
        ("blackMarketDurationMin", Number),
        ("blackMarketOfferCount", Number),
        ("blackMarketMaxQuantity", Number),
        ("blackMarketDiscountMin", Number),
        ("blackMarketDiscountMax", Number),
        ("blackMarketAnnounce", Words),
        ("blackMarketChannelId", Words),
        ("blackMarketRoleId", Words),
    ],
);

page_form!(
    /// The pace picked on `/economy-setup`, whose values the page holds.
    PacePick,
    "pace_pick",
    &[("preset", Words)],
);

page_form!(
    /// An item of the game. What its kind doesn't show isn't sent.
    ItemDetails,
    "item_details",
    &[
        ("name", Words),
        ("description", Words),
        ("emoji", Words),
        ("type", Words),
        ("price", Number),
        ("rarity", Words),
        ("levelRequired", Number),
        ("purchasable", Toggle),
        ("atkBonus", Number),
        ("defBonus", Number),
        ("spdBonus", Number),
        ("hpBonus", Number),
        ("enchantId", Words),
        ("enchantTier", Number),
        ("hpRestore", Number),
        ("energyRestore", Number),
        ("levelXpReward", Number),
        ("clanPointsReward", Number),
        ("raidAssaultBonus", Number),
        ("blackMarketEligible", Toggle),
        ("salvageable", Toggle),
    ],
);

page_form!(
    /// How hard a part of the game is. `confirmed` once the member accepted what it
    /// changes.
    DifficultyPick,
    "difficulty_pick",
    &[("difficulty", Words), ("confirmed", Words)],
);

page_form!(
    /// The word that starts a part of the game over; only the browser checks it, as
    /// the bot's page does.
    FreshStart,
    "fresh_start",
    &[("component", Words)],
);

page_form!(
    /// What a player has and is.
    PlayerFigures,
    "player_figures",
    &[
        ("balance", Number),
        ("level", Number),
        ("xp", Number),
        ("health", Number),
        ("energy", Number),
        ("attack", Number),
        ("defense", Number),
        ("speed", Number),
        ("maxHealth", Number),
        ("statPoints", Number),
        ("skillPoints", Number),
    ],
);

page_form!(
    /// An item put in the bag of a player.
    ItemGift,
    "item_gift",
    &[("itemId", Words), ("quantity", Number)],
);

page_form!(
    /// Whether the shop is open, where its orders go and its page on the web.
    /// `shownColor`: the colour the page showed, which isn't saved when it stays.
    ShopRules,
    "shop_rules",
    &[
        ("enabled", ToggleIfShown),
        ("approvalChannelId", WordsOrNull),
        ("logChannelId", WordsOrNull),
        ("graceDays", Number),
        ("webShopEnabled", ToggleIfShown),
        ("webShopTitle", Words),
        ("webShopAccentColor", Words),
        ("shownColor", Words),
        ("webShopDescription", Words),
        ("webShopBannerUrl", Words),
        ("webShopCustomCss", Words),
    ],
);

page_form!(
    /// What the shop sells. What its kind doesn't show isn't sent.
    OfferDetails,
    "offer_details",
    &[
        ("kind", Words),
        ("name", Words),
        ("price", Number),
        ("description", Words),
        ("roleId", Words),
        ("durationDays", Number),
        ("itemId", Words),
        ("quantity", Number),
        ("category", Words),
        ("imageUrl", Words),
        ("stock", Number),
        ("perMemberLimit", Number),
        ("minLevel", Number),
        ("requiredRoleIds", Several),
        ("requiresApproval", ToggleIfShown),
        ("giftable", ToggleIfShown),
    ],
);

page_form!(
    /// A promo code. `expiresAt`: its last day.
    CodeDetails,
    "code_details",
    &[
        ("code", Words),
        // `percent` or `amount`: what its value is.
        ("mode", Words),
        ("value", Number),
        ("maxUses", Number),
        ("expiresAt", WordsOrNull),
        ("offerIds", SeveralIfShown),
    ],
);

page_form!(
    /// The offers in the order the page shows them.
    OfferOrder,
    "offer_order",
    &[("ids", Several)],
);

page_form!(
    /// Why an order is refused.
    OrderRefusal,
    "order_refusal",
    &[("reason", Words)],
);
