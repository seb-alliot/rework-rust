//! The announcement of a lottery: while its tickets are sold, once it is drawn, and once
//! it is called off.
use runique::translation::Lang;

use super::words::{Words, say};
use crate::{
    look::{self, Button as Look},
    stored::{Offer, Prize, Terms},
};
use base_discord::{
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
    },
    server_content::emojis::Emojis,
};
use base_writing::sent_values::{cut_text, length};
use entities_games::{lottery::Model, lottery_winner as winner};

/// What Discord takes.
const LONGEST_FIELD: usize = 1024;
const LONGEST_LABEL: usize = 80;

const USUAL_COLOR: u32 = 0x58_65_F2;
const WON: u32 = 0x57_F2_87;
const OVER: u32 = 0x2B_2D_31;

/// What an open lottery sells and gives, and to how many.
pub(super) struct Sold<'a> {
    pub offers: &'a [Offer<'a>],
    pub prizes: &'a [Prize<'a>],
    pub participants: i64,
}

/// The prizes by rank, as many as a field holds: ten long ones don't fit.
fn listed_prizes(prizes: &[Prize<'_>], words: &Words) -> String {
    let lines: Vec<String> = prizes
        .iter()
        .enumerate()
        .map(|(at, prize)| format!("{}. {}", at + 1, words.prize(prize)))
        .collect();
    let all = lines.join("\n");
    if length(&all) <= LONGEST_FIELD {
        return all;
    }
    let others = |left: usize| {
        let more = words.say("lottery_embed_more", &[("count", &left.to_string())]);
        format!("\n{more}")
    };
    let mut kept = String::new();
    let mut count = 0;
    for line in &lines {
        let line = if count == 0 {
            line.clone()
        } else {
            format!("\n{line}")
        };
        let after = others(lines.len() - count - 1);
        if length(&kept) + length(&line) + length(&after) > LONGEST_FIELD {
            break;
        }
        kept.push_str(&line);
        count += 1;
    }
    if count == 0 {
        return cut_text(&all, LONGEST_FIELD).to_string();
    }
    format!("{kept}{}", others(lines.len() - count))
}

/// The fields of the announcement: what is won, what a ticket costs, when it is drawn.
fn fields(lottery: &Model, sold: &Sold<'_>, words: &Words) -> Vec<(String, String, bool)> {
    let named = |name: &str| words.say(name, &[]);
    let offers = sold.offers.iter().map(|offer| words.offer(&offer.terms));
    let offers = offers.collect::<Vec<_>>().join("\n");
    let ends = lottery.ends_at.and_utc().timestamp();
    let count = words.number(lottery.ticket_count.into());
    let pool = match lottery.max_tickets {
        None => words.say("lottery_embed_pool_value", &[("count", &count)]),
        Some(most) => {
            let most = words.number(most.into());
            words.say(
                "lottery_embed_pool_max",
                &[("count", &count), ("max", &most)],
            )
        }
    };
    let mut fields = vec![
        (
            named("lottery_embed_prizes"),
            listed_prizes(sold.prizes, words),
            false,
        ),
        (named("lottery_embed_offers"), offers, false),
        (
            named("lottery_embed_draw"),
            format!("<t:{ends}:F> (<t:{ends}:R>)"),
            true,
        ),
        (named("lottery_embed_pool"), pool, true),
        (
            named("lottery_embed_participants"),
            words.number(sold.participants),
            true,
        ),
    ];
    // Zero sets no limit.
    if lottery.max_tickets_per_member > 0 {
        let most = words.number(lottery.max_tickets_per_member.into());
        let limit = words.say("lottery_embed_limit_value", &[("count", &most)]);
        fields.push((named("lottery_embed_limit"), limit, true));
    }
    let roles = lottery.required_role_ids.as_deref().unwrap_or_default();
    if !roles.is_empty() {
        let roles: Vec<String> = roles.iter().map(|id| format!("<@&{id}>")).collect();
        fields.push((named("lottery_embed_roles"), roles.join(", "), true));
    }
    fields
}

/// A button as the staff dressed it: what it left empty stays as usual.
fn dressed(
    custom_id: String,
    look: Option<&Look<'_>>,
    (label, style): (String, Style),
    emojis: &Emojis,
) -> Button {
    let label = look
        .and_then(|look| look.label)
        .map_or(label, str::to_string);
    let style = match look.and_then(|look| look.style) {
        Some("primary") => Style::Primary,
        Some("secondary") => Style::Secondary,
        Some("success") => Style::Success,
        Some("danger") => Style::Danger,
        _ => style,
    };
    let button = Button::new(style, custom_id, cut_text(&label, LONGEST_LABEL));
    match look.and_then(|look| look.emoji) {
        Some(emoji) => button.with_emoji(&emojis.draw(emoji)),
        None => button,
    }
}

/// The announcement while tickets are sold, with a button for each offer. The bot knows
/// them by their names.
pub(super) fn open(lottery: &Model, sold: &Sold<'_>, words: &Words, emojis: &Emojis) -> Message {
    let look = look::appearance(&lottery.appearance);
    let color = look.embed_color.as_deref();
    let color = color.and_then(|color| u32::from_str_radix(color.trim_start_matches('#'), 16).ok());
    let embed = Embed {
        title: lottery.title.clone(),
        description: Some(lottery.description.clone()).filter(|text| !text.is_empty()),
        color: color.unwrap_or(USUAL_COLOR),
        fields: fields(lottery, sold, words),
        image: look.image_url.map(str::to_string),
        ..Embed::default()
    };

    let offers = sold.offers.iter().enumerate().map(|(at, offer)| {
        let style = match offer.terms {
            Terms::Free { .. } => Style::Success,
            _ => Style::Primary,
        };
        let usual = (words.offer(&offer.terms), style);
        let custom_id = format!("lottery:buy:{}:{at}", lottery.id);
        dressed(custom_id, offer.button.as_ref(), usual, emojis)
    });
    let mine = dressed(
        format!("lottery:mine:{}", lottery.id),
        look.mine_button.as_ref(),
        (words.say("lottery_button_mine", &[]), Style::Secondary),
        emojis,
    );
    Message::embed(embed).with_components(vec![
        Component::buttons(offers.collect()),
        Component::buttons(vec![mine]),
    ])
}

pub(super) fn drawn(
    lottery: &Model,
    winners: &[winner::Model],
    participants: i64,
    words: &Words,
) -> Message {
    let (color, description) = if winners.is_empty() {
        (OVER, words.say("lottery_drawn_none", &[]))
    } else {
        let lines: Vec<String> = winners.iter().map(|winner| words.result(winner)).collect();
        (WON, lines.join("\n"))
    };
    let tickets = words.number(lottery.ticket_count.into());
    let participants = words.number(participants);
    let footer = words.say(
        "lottery_drawn_footer",
        &[("tickets", &tickets), ("participants", &participants)],
    );
    Message::embed(Embed {
        title: words.say("lottery_drawn_title", &[("title", &lottery.title)]),
        description: Some(description),
        color,
        footer: Some(footer),
        ..Embed::default()
    })
    .with_components(Vec::new())
}

pub(super) fn cancelled(lottery: &Model, lang: Lang) -> Message {
    Message::embed(Embed {
        title: say(
            lang,
            "lottery_cancelled_title",
            &[("title", &lottery.title)],
        ),
        description: Some(say(lang, "lottery_cancelled_desc", &[])),
        color: OVER,
        ..Embed::default()
    })
    .with_components(Vec::new())
}
