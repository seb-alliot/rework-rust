//! What a drop looks like in its channel, open then over.
use runique::translation::Lang;

use super::super::{history::KINDS, settings::ITEM};
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use base_writing::format::{filled, grouped_number};
use entities_games::drop;

const OPEN: u32 = 0x5865f2;
const JACKPOT: u32 = 0xfee75c;
const PICKED_UP: u32 = 0x57f287;
const LEFT_THERE: u32 = 0x2b2d31;

/// A text of the bot, each `{key}` replaced by its value.
pub(super) fn said(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    let text = lang.get(&format!("bot.{name}")).into_owned();
    values
        .iter()
        .fold(text, |text, (key, value)| filled(text, key, value))
}

/// What the drop gives: an item goes by its own name.
pub(super) fn resource(lang: Lang, kind: &str, item: Option<&str>) -> String {
    if let Some(item) = item.filter(|_| kind == ITEM) {
        return item.to_string();
    }
    let kind = if KINDS.contains(&kind) { kind } else { "XP" };
    said(lang, &format!("drop_resource_{}", kind.to_lowercase()), &[])
}

pub(super) fn amount(lang: Lang, amount: i64) -> String {
    grouped_number(amount, lang.code())
}

/// The message of a drop that just fell. The names come last among the values: what an
/// item is called may hold braces.
pub(super) fn open(drop: &drop::Model, lang: Lang, item: Option<&str>) -> Message {
    let amount = amount(lang, drop.amount.into());
    let resource = resource(lang, &drop.kind, item);
    let winners = drop.max_claims.to_string();
    let closes = format!("<t:{}:R>", drop.expires_at.and_utc().timestamp());
    let text = match drop.mode.as_str() {
        "RACE" => "drop_announce_desc_race",
        "WINDOW" => "drop_announce_desc_window",
        _ => "drop_announce_desc_first",
    };
    let values = [
        ("amount", amount.as_str()),
        ("winners", winners.as_str()),
        ("closes", closes.as_str()),
        ("resource", resource.as_str()),
    ];
    let color = if drop.jackpot { JACKPOT } else { OPEN };
    message(drop, lang, said(lang, text, &values), color, true)
}

/// Who picked up a drop: the first of them, and how many in all.
pub(super) struct Winners {
    pub named: Vec<String>,
    pub count: u64,
}

/// The same message once the drop is over.
pub(super) fn over(
    drop: &drop::Model,
    lang: Lang,
    item: Option<&str>,
    winners: &Winners,
) -> Message {
    let amount = amount(lang, drop.amount.into());
    let resource = resource(lang, &drop.kind, item);
    if winners.count == 0 {
        let values = [("amount", amount.as_str()), ("resource", resource.as_str())];
        let text = said(lang, "drop_closed_desc_empty", &values);
        return message(drop, lang, text, LEFT_THERE, false);
    }
    let named: Vec<String> = winners.named.iter().map(|id| format!("<@{id}>")).collect();
    let mut told = named.join(", ");
    let others = winners.count.saturating_sub(named.len() as u64);
    if others > 0 {
        let others = said(lang, "drop_closed_more", &[("count", &others.to_string())]);
        told = format!("{told} {others}");
    }
    let values = [
        ("amount", amount.as_str()),
        ("winners", told.as_str()),
        ("resource", resource.as_str()),
    ];
    let text = said(lang, "drop_closed_desc", &values);
    message(drop, lang, text, PICKED_UP, false)
}

fn message(drop: &drop::Model, lang: Lang, text: String, color: u32, is_open: bool) -> Message {
    let title = if drop.jackpot {
        "drop_jackpot_title"
    } else {
        "drop_announce_title"
    };
    let (style, label) = if is_open {
        (Style::Success, "drop_claim_button")
    } else {
        (Style::Secondary, "drop_claimed_button")
    };
    let name = format!("drop_claim:{}", drop.id);
    let button = Button::new(style, name, said(lang, label, &[])).disabled(!is_open);
    let embed = Embed {
        title: said(lang, title, &[]),
        description: Some(text),
        color,
        ..Embed::default()
    };
    Message::embed(embed).with_components(vec![Component::buttons(vec![button])])
}
