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
        Message,
        action_card::{ActionCard, MenuAction, MenuGroup},
        components::{Button, Style},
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

/// The prizes by rank, as many as fit under their title: ten long ones don't fit.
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

fn block(name: &str, value: &str) -> String {
    format!("**{name}**\n{value}")
}

/// What is won, what a ticket costs, when it is drawn and who may play. The offers keep
/// their real terms, whatever their buttons say.
fn body(lottery: &Model, sold: &Sold<'_>, words: &Words) -> Vec<String> {
    let named = |name: &str| words.say(name, &[]);
    let offers = sold.offers.iter().map(|offer| words.offer(&offer.terms));
    let offers = offers.collect::<Vec<_>>().join("\n");
    let ends = lottery.ends_at.and_utc().timestamp();
    let ends = format!("<t:{ends}:F> (<t:{ends}:R>)");
    let prizes = listed_prizes(sold.prizes, words);
    let mut body = vec![
        lottery.description.clone(),
        block(&named("lottery_embed_prizes"), &prizes),
        block(&named("lottery_embed_offers"), &offers),
        block(&named("lottery_embed_draw"), &ends),
    ];
    let roles = lottery.required_role_ids.as_deref().unwrap_or_default();
    if !roles.is_empty() {
        let roles: Vec<String> = roles.iter().map(|id| format!("<@&{id}>")).collect();
        body.push(block(&named("lottery_embed_roles"), &roles.join(", ")));
    }
    body
}

/// The tickets in play, those who hold some, and how many a member may take.
fn facts(lottery: &Model, participants: i64, words: &Words) -> Vec<String> {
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
    let fact = |name: &str, value: &str| format!("**{}** {value}", words.say(name, &[]));
    let mut facts = vec![
        fact("lottery_embed_pool", &pool),
        fact("lottery_embed_participants", &words.number(participants)),
    ];
    // Zero sets no limit.
    if lottery.max_tickets_per_member > 0 {
        let most = words.number(lottery.max_tickets_per_member.into());
        facts.push(words.say("lottery_embed_limit_value", &[("count", &most)]));
    }
    facts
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

/// A button for each offer. The bot knows them by their names.
pub(crate) fn offer_buttons(
    lottery: &Model,
    offers: &[Offer<'_>],
    words: &Words,
    emojis: &Emojis,
) -> Vec<Button> {
    let button = |(at, offer): (usize, &Offer<'_>)| {
        let style = match offer.terms {
            Terms::Free { .. } => Style::Success,
            _ => Style::Primary,
        };
        let usual = (words.offer(&offer.terms), style);
        let custom_id = format!("lottery:buy:{}:{at}", lottery.id);
        dressed(custom_id, offer.button.as_ref(), usual, emojis)
    };
    offers.iter().enumerate().map(button).collect()
}

/// Two buttons at the most: with two offers, a member's own tickets go in the menu;
/// beyond, the bot answers with the offers to whoever asks.
fn actions(
    lottery: &Model,
    offers: &[Offer<'_>],
    mine_look: Option<&Look<'_>>,
    words: &Words,
    emojis: &Emojis,
) -> (Vec<Button>, Vec<MenuGroup>) {
    let mine_id = format!("lottery:mine:{}", lottery.id);
    let mine_label = words.say("lottery_button_mine", &[]);
    if offers.len() == 2 {
        let label = mine_look.and_then(|look| look.label).unwrap_or(&mine_label);
        let title = words.say("action_menu_member", &[]);
        let menu = MenuGroup::new(title, vec![MenuAction::new(mine_id, label)]);
        return (offer_buttons(lottery, offers, words, emojis), vec![menu]);
    }

    let mut buttons = if offers.len() > 2 {
        let label = words.say("lottery_button_pick", &[]);
        let custom_id = format!("lottery:pick:{}", lottery.id);
        vec![Button::new(Style::Primary, custom_id, label)]
    } else {
        offer_buttons(lottery, offers, words, emojis)
    };
    let usual = (mine_label, Style::Secondary);
    buttons.push(dressed(mine_id, mine_look, usual, emojis));
    (buttons, Vec::new())
}

/// The announcement while tickets are sold.
pub(super) fn open(lottery: &Model, sold: &Sold<'_>, words: &Words, emojis: &Emojis) -> Message {
    let look = look::appearance(&lottery.appearance);
    let color = look.embed_color.as_deref();
    let color = color.and_then(|color| u32::from_str_radix(color.trim_start_matches('#'), 16).ok());
    let mine_look = look.mine_button.as_ref();
    let (buttons, menu) = actions(lottery, sold.offers, mine_look, words, emojis);
    Message::from(ActionCard {
        color: color.unwrap_or(USUAL_COLOR),
        title: lottery.title.clone(),
        body: body(lottery, sold, words),
        image: look.image_url.map(str::to_string),
        facts: facts(lottery, sold.participants, words),
        buttons,
        menu,
    })
}

pub(super) fn drawn(
    lottery: &Model,
    winners: &[winner::Model],
    participants: i64,
    words: &Words,
) -> Message {
    let (color, results) = if winners.is_empty() {
        (OVER, words.say("lottery_drawn_none", &[]))
    } else {
        let lines: Vec<String> = winners.iter().map(|winner| words.result(winner)).collect();
        (WON, lines.join("\n"))
    };
    let tickets = words.number(lottery.ticket_count.into());
    let participants = words.number(participants);
    let sold = words.say(
        "lottery_drawn_footer",
        &[("tickets", &tickets), ("participants", &participants)],
    );
    Message::from(ActionCard {
        color,
        title: words.say("lottery_drawn_title", &[("title", &lottery.title)]),
        body: vec![results],
        facts: vec![sold],
        ..ActionCard::default()
    })
}

pub(super) fn cancelled(lottery: &Model, lang: Lang) -> Message {
    let title = [("title", lottery.title.as_str())];
    Message::from(ActionCard {
        color: OVER,
        title: say(lang, "lottery_cancelled_title", &title),
        body: vec![say(lang, "lottery_cancelled_desc", &[])],
        ..ActionCard::default()
    })
}
