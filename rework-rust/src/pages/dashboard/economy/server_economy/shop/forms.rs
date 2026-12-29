//! The forms of the settings, of an offer and of a code.
use runique::prelude::*;

use super::{
    Reader,
    bot_answers::{Code, Kind, Offer, Role},
};
use base_web::custom_domain::dashboard_url;
use tools::{
    forms::form_choices::{Choice, SelectOption, with_missing_choices, with_missing_ids},
    writing::translated_texts::{text, text_with},
};

pub(super) const USUAL_PERIOD: i64 = 30;

const USUAL_XP: i64 = 500;

/// The colour of a shop that picked none.
const USUAL_COLOR: &str = "#818cf8";

#[derive(Serialize)]
pub(super) struct SettingsForm<'a> {
    saves: String,
    is_open: bool,
    channels: Vec<SelectOption>,
    log_channels: Vec<SelectOption>,
    grace_days: i64,
    has_page: bool,
    page_hint: String,
    page_address: String,
    title: &'a str,
    description: &'a str,
    color: &'a str,
    banner: &'a str,
    css: &'a str,
}

#[derive(Serialize)]
pub(super) struct OfferForm<'a> {
    title: String,
    saves: String,
    closes_to: &'a str,
    pub(super) kind: &'static str,
    kinds: Vec<SelectOption>,
    hints: Vec<KindHint>,
    pub(super) name: &'a str,
    price_label: String,
    pub(super) price: i64,
    description: &'a str,
    pub(super) roles: Vec<Choice>,
    pub(super) role_id: &'a str,
    /// Empty for a role kept forever.
    duration: String,
    period: i64,
    pub(super) items: Vec<Choice>,
    pub(super) item_id: &'a str,
    pub(super) quantity: i64,
    xp: i64,
    pub(super) category: &'a str,
    image: &'a str,
    pub(super) stock: String,
    per_member: String,
    min_level: i64,
    all_roles: Vec<RoleBox<'a>>,
    required_roles: &'a [String],
    needs_approval: bool,
    is_giftable: bool,
}

/// A box to check.
#[derive(Serialize)]
struct RoleBox<'a> {
    id: String,
    name: String,
    /// `None` for a role without its own.
    color: Option<&'a str>,
}

#[derive(Serialize)]
struct KindHint {
    kind: &'static str,
    hint: String,
}

#[derive(Serialize)]
pub(super) struct CodeForm<'a> {
    title: String,
    saves: String,
    closes_to: &'a str,
    pub(super) code: &'a str,
    modes: Vec<SelectOption>,
    value: String,
    pub(super) max_uses: String,
    /// Its last day, as a field reads it; empty without one.
    pub(super) expires_at: String,
    pub(super) offers: Vec<Choice>,
    picked: &'a [String],
}

/// What a switch leads to.
pub(super) fn switched(is_on: bool) -> &'static str {
    if is_on { "off" } else { "on" }
}

fn or_empty(value: Option<i64>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
}

impl<'a> Reader<'a> {
    pub(super) fn settings(&self, guild_id: &str) -> SettingsForm<'a> {
        let settings = &self.answer.settings;
        let channels = |saved: &Option<String>| {
            let channels = self.answer.channels.iter().map(|channel| Choice {
                id: channel.id.clone(),
                name: format!("#{}", channel.name),
            });
            let none = SelectOption::of("", "ste_announce_none", saved.is_none());
            let kept = with_missing_choices(channels.collect(), &[saved], "#");
            std::iter::once(none)
                .chain(kept.into_iter().map(|channel| SelectOption {
                    picked: Some(&channel.id) == saved.as_ref(),
                    value: channel.id,
                    label: channel.name,
                }))
                .collect()
        };
        let written = |value: &'a Option<String>| value.as_deref().unwrap_or_default();
        SettingsForm {
            saves: format!("{}/settings", self.address),
            is_open: settings.enabled,
            channels: channels(&settings.approval_channel_id),
            log_channels: channels(&settings.log_channel_id),
            grace_days: settings.grace_days,
            has_page: settings.web_shop_enabled,
            page_hint: text_with("ste_shop_web_url", &[("id", guild_id)]),
            page_address: format!("{}/boutique/{guild_id}", dashboard_url()),
            title: written(&settings.web_shop_title),
            description: written(&settings.web_shop_description),
            color: settings
                .web_shop_accent_color
                .as_deref()
                .unwrap_or(USUAL_COLOR),
            banner: written(&settings.web_shop_banner_url),
            css: written(&settings.web_shop_custom_css),
        }
    }

    pub(super) fn offer_form(&self, edited: Option<&'a Offer>) -> OfferForm<'a> {
        let kind = edited.map_or(Kind::Role, |offer| offer.kind);
        let (kind_id, ..) = kind.texts();
        let of_kind = |asked: Kind| edited.filter(|_| kind == asked);
        let written = |read: fn(&Offer) -> &Option<String>| {
            edited
                .and_then(|offer| read(offer).as_deref())
                .unwrap_or_default()
        };
        let named = |role: &Role| Choice {
            id: role.id.clone(),
            name: format!("@{}", role.name),
        };
        let roles = &self.answer.roles;
        let given = roles.iter().filter(|role| role.assignable).map(named);
        let role_id = edited.and_then(|offer| offer.role_id.as_deref());
        let required = edited.map_or(&[][..], |offer| &offer.required_role_ids);
        OfferForm {
            title: text(if edited.is_some() {
                "ste_shop_offer_edit"
            } else {
                "ste_shop_offer_add"
            }),
            saves: format!(
                "{}/offers/save/{}",
                self.address,
                edited.map_or("new", |offer| &offer.id)
            ),
            closes_to: self.address,
            kind: kind_id,
            kinds: Kind::ALL
                .into_iter()
                .map(|other| {
                    let (id, name, _) = other.texts();
                    SelectOption::of(id, name, other == kind)
                })
                .collect(),
            hints: Kind::ALL
                .into_iter()
                .map(|kind| {
                    let (kind, _, hint) = kind.texts();
                    KindHint {
                        kind,
                        hint: text(hint),
                    }
                })
                .collect(),
            name: edited.map_or("", |offer| &offer.name),
            price_label: text_with(
                "ste_shop_price",
                &[("currency", &self.answer.currency.name)],
            ),
            price: edited.map_or(100, |offer| offer.price),
            description: edited.map_or("", |offer| &offer.description),
            roles: with_missing_ids(
                given.collect(),
                role_id.into_iter(),
                &format!("⚠ @{}", self.role_name(role_id)),
            ),
            role_id: role_id.unwrap_or_default(),
            duration: or_empty(of_kind(Kind::Role).and_then(|offer| offer.duration_days)),
            period: of_kind(Kind::Subscription)
                .and_then(|offer| offer.duration_days)
                .unwrap_or(USUAL_PERIOD),
            items: self
                .answer
                .items
                .iter()
                .map(|item| Choice {
                    id: item.id.clone(),
                    name: item.label(),
                })
                .collect(),
            item_id: written(|offer| &offer.item_id),
            quantity: of_kind(Kind::Item).map_or(1, |offer| offer.quantity),
            xp: of_kind(Kind::Xp).map_or(USUAL_XP, |offer| offer.quantity),
            category: written(|offer| &offer.category),
            image: written(|offer| &offer.image_url),
            stock: or_empty(edited.and_then(|offer| offer.stock)),
            per_member: or_empty(edited.and_then(|offer| offer.per_member_limit)),
            min_level: edited.map_or(0, |offer| offer.min_level),
            all_roles: with_missing_ids(
                roles.iter().map(named).collect(),
                required.iter().map(String::as_str),
                "@",
            )
            .into_iter()
            .map(|Choice { id, name }| RoleBox {
                color: self
                    .role(Some(&id))
                    .map(|role| role.color.as_str())
                    .filter(|color| *color != "#000000"),
                id,
                name,
            })
            .collect(),
            required_roles: required,
            needs_approval: edited.is_some_and(|offer| offer.requires_approval),
            is_giftable: edited.is_none_or(|offer| offer.giftable),
        }
    }

    pub(super) fn code_form(&self, edited: Option<&'a Code>) -> CodeForm<'a> {
        let is_amount = edited.is_some_and(|code| code.percent_off.is_none());
        let currency = &self.answer.currency.name;
        CodeForm {
            title: text(if edited.is_some() {
                "ste_shop_code_edit"
            } else {
                "ste_shop_code_add"
            }),
            saves: format!(
                "{}/codes/save/{}",
                self.address,
                edited.map_or("new", |code| &code.id)
            ),
            closes_to: self.address,
            code: edited.map_or("", |code| &code.code),
            modes: vec![
                SelectOption::of("percent", "ste_shop_code_percent", !is_amount),
                SelectOption {
                    value: "amount".to_owned(),
                    label: text_with("ste_shop_code_amount", &[("currency", currency)]),
                    picked: is_amount,
                },
            ],
            value: or_empty(edited.map_or(Some(10), |code| code.percent_off.or(code.amount_off))),
            max_uses: or_empty(edited.and_then(|code| code.max_uses)),
            expires_at: edited
                .and_then(|code| code.expires_at)
                .map(|end| end.with_timezone(&self.zone).format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            offers: self
                .answer
                .offers
                .iter()
                .map(|offer| Choice {
                    id: offer.id.clone(),
                    name: offer.name.clone(),
                })
                .collect(),
            picked: edited.map_or(&[], |code| &code.offer_ids),
        }
    }
}
