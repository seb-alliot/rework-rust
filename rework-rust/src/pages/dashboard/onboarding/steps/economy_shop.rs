//! What the currency buys: a few objects, each at the price the member gives it. The
//! form of each is on the screen; `steps/economy-shop.js` sends those that are picked.
use runique::prelude::*;

use super::{SentField, economy::USUAL_EMOJI};
use crate::{
    PATH,
    presets::shop_items::{Effect, ITEMS, ShopItem},
    screen_frame::Frame,
    server_language::ServerLanguage,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use form_shared::{page_form::PageForm, settings_parts::ON};
use guild_economy::formulaires::Item;
use tools::{
    discord::discord_text::{Piece, pieces},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/economy-shop.html";

const TEXTS: &[&str] = &[
    "obx_continue",
    "obx_creating",
    "obx_skip",
    "onb_economy_shop_lead",
    "onb_economy_shop_preview_title",
    "onb_economy_shop_price",
    "onb_economy_shop_title",
];

/// What `steps/economy-shop.js` says.
const SAID: &[&str] = &[
    "onb_economy_shop_empty",
    "onb_economy_shop_selected",
    "onb_shop_items_kept",
];

#[derive(Serialize)]
struct ShopScreen {
    address: String,
    form: &'static str,
    frame: Frame,
    channel: String,
    items: Vec<ShownItem>,
    choices: Choices,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct ShownItem {
    key: &'static str,
    name: String,
    description: String,
    emoji: Vec<Piece>,
    effect: String,
    price: i32,
    /// What its form sends besides its price.
    sent: Vec<SentField>,
}

/// What `steps/economy-shop.js` starts from.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Choices {
    items: Vec<ItemLine>,
    /// The currency of who skipped the step before.
    usual_currency: String,
    usual_emoji: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ItemLine {
    key: &'static str,
    /// Its emoji and its name.
    title: String,
    effect: String,
    is_usual: bool,
}

pub async fn show_economy_shop(visit: Visit) -> Result<Response, Failure> {
    let language = ServerLanguage::of(&visit).await;
    let items: Vec<ShownItem> = ITEMS
        .iter()
        .map(|item| ShownItem::of(item, language))
        .collect();
    let lines = ITEMS.iter().zip(&items).map(|(item, shown)| ItemLine {
        key: item.key,
        title: format!("{} {}", item.emoji, shown.name),
        effect: shown.effect.clone(),
        is_usual: item.is_usual,
    });
    let screen = ShopScreen {
        address: link_to(visit.guild_id(), PATH),
        form: Item::NAME,
        frame: Frame::of("economy-shop"),
        channel: language.text("bot_ch_economy"),
        choices: Choices {
            items: lines.collect(),
            usual_currency: language.text("bot_currency_coins"),
            usual_emoji: USUAL_EMOJI,
        },
        items,
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

impl ShownItem {
    fn of(item: &ShopItem, language: ServerLanguage) -> Self {
        let (name, description) = item.written(language);
        let mut sent = vec![
            SentField::new("name", &name),
            SentField::new("description", &description),
            SentField::new("emoji", item.emoji),
            SentField::new("type", item.kind),
            SentField::new("rarity", item.rarity),
            SentField::new("purchasable", ON),
            SentField::new("salvageable", ON),
        ];
        // The black market sells cheaper: what gives levels stays out of it.
        if !matches!(item.effect, Effect::Experience(_)) {
            sent.push(SentField::new("blackMarketEligible", ON));
        }
        if let Some((field, value)) = item.effect.sent() {
            sent.push(SentField::new(field, &value.to_string()));
        }
        Self {
            key: item.key,
            name,
            description,
            emoji: pieces(item.emoji),
            effect: item.effect.said(),
            price: item.price,
            sent,
        }
    }
}

impl Effect {
    /// The field of `Item` it fills, and its value.
    fn sent(self) -> Option<(&'static str, i32)> {
        match self {
            Self::Health(value) => Some(("hpRestore", value)),
            Self::Energy(value) => Some(("energyRestore", value)),
            Self::Experience(value) => Some(("levelXpReward", value)),
            Self::None => None,
        }
    }

    fn said(self) -> String {
        let (name, value) = match self {
            Self::Health(value) => ("onb_economy_shop_effect_hp", value),
            Self::Energy(value) => ("onb_economy_shop_effect_energy", value),
            Self::Experience(value) => ("onb_economy_shop_effect_xp", value),
            Self::None => return text("onb_economy_shop_effect_none"),
        };
        text_with(name, &[("value", &value.to_string())])
    }
}
