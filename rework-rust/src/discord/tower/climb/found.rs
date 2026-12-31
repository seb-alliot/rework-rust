//! What the Tower gives and sells: a piece left by an opponent, a blessing, a merchant.
use base_discord::requests::messages::components::{Component, Style};
use guild_rpg::tower::{
    choices::OfferKind,
    engine::state::ClimbState,
    numbers::{
        blessings::{Blessing, blessing},
        gear::Gear,
        merchant::{MerchantRules, Offer},
        prices,
    },
};

use super::{
    gear::{GearTexts, worn_at},
    names::{TowerNames, slot_icon},
    page::Page,
};
use crate::home::{look::TowerLook, sheet::Sheet};

/// A piece to wear, or to leave for some gold.
pub(super) fn loot(page: &Page<'_>, found: &Gear, sheet: &mut Sheet) -> Vec<Component> {
    let seat = page.seat;
    let worn = worn_at(&page.climb.gear, found.slot);
    let change = seat.gear_change(found, worn);
    let change = if change.is_empty() {
        seat.said("tower_loot_same")
    } else {
        change
    };
    let title = seat.told("tower_loot_title", &[("slot", &seat.slot(found.slot))]);
    sheet.lines(&[
        format!("### {title}"),
        format!(
            "**{}** {}",
            seat.said("tower_loot_new"),
            seat.gear_line(Some(found))
        ),
        format!(
            "**{}** {}",
            seat.said("tower_loot_current"),
            seat.gear_line(worn)
        ),
        format!("-# {}", seat.told("tower_loot_diff", &[("diff", &change)])),
    ]);
    let gold = prices::scrap(page.level);
    let scrap = seat.told("tower_btn_scrap", &[("gold", &gold)]);
    let equip = seat.said("tower_btn_equip");
    vec![
        Component::buttons(vec![
            page.act("eq", Style::Success, "success", &equip),
            page.act("ds", Style::Secondary, "coins", &scrap),
        ]),
        page.controls(),
    ]
}

pub(super) fn blessings(page: &Page<'_>, sheet: &mut Sheet) -> Vec<Component> {
    let (seat, climb) = (page.seat, page.climb);
    let offered = climb.blessing_choices.iter();
    let offered: Vec<&Blessing> = offered.filter_map(|id| blessing(id)).collect();
    let mut lines = vec![format!("### {}", seat.said("tower_blessing_title"))];
    lines.extend(offered.iter().map(|offer| {
        let rank = climb.blessings.get(offer.id).copied().unwrap_or(0);
        let (icon, name) = (seat.icon(offer.icon), seat.blessing(offer.id));
        let (most, about) = (offer.max_rank, seat.about("blessing", offer.id));
        format!("{icon} **{name}** ({rank}/{most}) — {about}")
    }));
    sheet.lines(&lines);
    let buttons = offered.iter().enumerate().map(|(at, offer)| {
        let name = seat.blessing(offer.id);
        page.act(&format!("b{at}"), Style::Primary, offer.icon, &name)
    });
    vec![Component::buttons(buttons.collect()), page.controls()]
}

/// The rules of the merchants the climb started with; the oldest climbs follow those of the
/// day.
fn merchant_rules(page: &Page<'_>) -> MerchantRules {
    if let Some(rules) = &page.climb.rules {
        return rules.merchant.clone();
    }
    let merchant = &page.rules.merchant;
    MerchantRules {
        heal_percent: merchant.heal_percent,
        gear_price: merchant.gear_price,
        gear_price_per_floor: merchant.gear_price_per_floor,
        ..MerchantRules::default()
    }
}

pub(super) fn merchant(page: &Page<'_>, sheet: &mut Sheet) -> Vec<Component> {
    let (seat, climb) = (page.seat, page.climb);
    let rules = merchant_rules(page);
    // Its icon, and its name.
    let sold = |offer: &Offer| match (&offer.gear, offer.kind) {
        (Some(gear), _) => (seat.icon(slot_icon(gear.slot)), gear.name.clone()),
        (None, OfferKind::Heal) => {
            let percent = rules.heal_percent;
            let name = seat.told("tower_offer_heal", &[("percent", &percent)]);
            (seat.icon("rpgHp"), name)
        }
        (None, _) => (seat.icon("rpgPotion"), seat.said("tower_offer_potion")),
    };
    let coin = seat.coin();
    let title = seat.said("tower_merchant_title");
    let mut lines = vec![format!("### {} {title}", seat.icon("rpgShop"))];
    lines.extend(climb.merchant.iter().map(|offer| {
        let ((icon, name), price) = (sold(offer), offer.price);
        let numbers = offer.gear.as_ref().map_or_else(String::new, |gear| {
            format!(" · {} {}", seat.rarity_of(gear), seat.numbers_of(gear))
        });
        let price = if offer.is_sold {
            format!("~~{price}~~ {}", seat.said("tower_offer_sold"))
        } else {
            format!("**{price}** {coin}")
        };
        format!("{icon} {name}{numbers} — {price}")
    }));
    sheet.lines(&lines);
    let buttons = climb.merchant.iter().enumerate().map(|(at, offer)| {
        let label = format!("{} ({})", sold(offer).1, offer.price);
        page.act_with(&format!("m{at}"), Style::Primary, "", &label)
            .disabled(offer.is_sold || climb.gold < offer.price)
    });
    let mut buttons: Vec<_> = buttons.collect();
    buttons.push(page.go_away());
    let mut rows = vec![Component::buttons(buttons)];
    if may_renew(climb) {
        let price = rules.renewal_price(page.level);
        let label = seat.told("tower_btn_reroll", &[("price", &price)]);
        let renew = page.act("rr", Style::Secondary, "rpgRefresh", &label);
        let is_refused = climb.merchant_rerolled || climb.gold < price;
        rows.push(Component::buttons(vec![renew.disabled(is_refused)]));
    }
    rows
}

/// Only gear is drawn again.
fn may_renew(climb: &ClimbState) -> bool {
    let mut offers = climb.merchant.iter();
    offers.any(|offer| offer.kind == OfferKind::Gear && !offer.is_sold)
}
