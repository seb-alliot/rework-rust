//! What a member sees of a lottery for themselves: their tickets, and all its offers when
//! they don't fit under the announcement.
use runique::{prelude::*, translation::Lang};

use super::Clicker;
use crate::{
    announcement::{self, Words, say},
    stored::{self, Terms},
};
use base_database::db::now;
use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use base_writing::format::grouped_number;
use entities_games::{lottery_entry as entry, lottery_purchase as purchase};

/// The part of the tickets a member holds, in percent, to a tenth: `12,5` or `12.5`.
pub(super) fn chance(held: i32, total: i32, lang: Lang) -> String {
    let tenths = if total > 0 {
        (f64::from(held) / f64::from(total) * 1000.0).round() as i64
    } else {
        0
    };
    let (whole, rest) = (tenths / 10, tenths % 10);
    let whole = grouped_number(whole, lang.code());
    match (rest, lang.code()) {
        (0, _) => whole,
        (rest, "fr") => format!("{whole},{rest}"),
        (rest, _) => format!("{whole}.{rest}"),
    }
}

/// The tickets the member holds, and what they still wait for.
pub async fn held_by(db: &ADb, clicker: &Clicker<'_>, lottery_id: &str) -> Result<String, DbErr> {
    let (lang, user_id) = (clicker.lang, clicker.user_id);
    let Some(lottery) = clicker.lottery(db, lottery_id).await? else {
        return Ok(say(lang, "lottery_buy_gone", &[]));
    };
    let held = search!(entry::Entity => LotteryId eq lottery_id, UserId eq user_id).first(db);
    let waiting = search!(purchase::Entity =>
        LotteryId eq lottery_id, UserId eq user_id, Status eq "PENDING")
    .first(db);
    let (held, waiting) = tokio::try_join!(held, waiting)?;

    let number = |number: i32| grouped_number(number.into(), lang.code());
    let mut told = match held.map_or(0, |entry| entry.tickets) {
        0 => say(lang, "lottery_mine_none", &[]),
        held => {
            let total = lottery.ticket_count;
            let chance = chance(held, total, lang);
            let (held, total) = (number(held), number(total));
            let values = [("held", &*held), ("total", &*total), ("chance", &*chance)];
            say(lang, "lottery_mine", &values)
        }
    };
    if let Some(waiting) = &waiting
        && let Some(Terms::Custom { label, .. }) =
            stored::offer(&waiting.offer).map(|offer| offer.terms)
    {
        let tickets = number(waiting.tickets);
        let values = [("tickets", tickets.as_str()), ("cost", label)];
        told.push('\n');
        told.push_str(&say(lang, "lottery_mine_pending", &values));
    }
    Ok(told)
}

/// A button for each offer of the lottery.
pub async fn offers_to_pick(
    db: &ADb,
    clicker: &Clicker<'_>,
    lottery_id: &str,
) -> Result<Message, DbErr> {
    let lang = clicker.lang;
    let refused = |name: &str| Message::text(say(lang, name, &[]));
    let Some(lottery) = clicker.lottery(db, lottery_id).await? else {
        return Ok(refused("lottery_buy_gone"));
    };
    if lottery.status != "OPEN" || lottery.ends_at <= now() {
        return Ok(refused("lottery_buy_closed"));
    }
    if let Some(told) = clicker.lacks_role(&lottery) {
        return Ok(Message::text(told));
    }
    let offers = stored::offers(&lottery.offers);
    if offers.is_empty() {
        return Ok(refused("lottery_buy_gone"));
    }
    let words = Words::read(db, &lottery.guild_id, lang, &offers, &[]).await?;
    let emojis = Emojis::of_discord().await;
    let buttons = announcement::offer_buttons(&lottery, &offers, &words, &emojis);
    let text = words.say("lottery_pick_offer", &[]);
    Ok(Message::text(text).with_components(vec![Component::buttons(buttons)]))
}
