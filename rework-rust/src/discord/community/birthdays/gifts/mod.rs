//! The coins members offer to who is celebrated, from the button under the announcement.
pub mod economy;

use runique::prelude::*;

use self::economy::{Economy, Transfer};
use super::{
    answers::{celebrating_server, tell, write_to},
    counters::counted_again,
};
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Mentions, Message, menus::Choice},
    server_content::server,
};
use base_discord_people::identities;
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::forms::{Form, MenuField, TextField},
    sending::calls::{Call, ComponentCall, FormCall},
};
use entities_community_life::{
    birthday_announcement as announcement, birthday_config as config, birthday_gift as gift,
};

/// Before the identifier of the announcement.
pub const FORM: &str = "bday:giftform:";
const RECIPIENT: &str = "recipient";
const RECIPIENT_AMONG_ALL: &str = "recipient_user";
const AMOUNT: &str = "amount";
const LONGEST_AMOUNT: u16 = 9;

const MOST_CHOICES: usize = 25;
const LONGEST_CHOICE: usize = 100;
const PICTURE: u16 = 64;
/// Discord waits three seconds for the form: past this, identifiers stand for the names.
const NAMES_WAIT: Duration = Duration::from_millis(1500);

/// The announcement a gift goes through.
struct Offer {
    /// All those it celebrates.
    celebrated: Vec<String>,
    /// Those who may receive something from this member.
    recipients: Vec<String>,
    economy: Economy,
}

/// `None` once the member is told why they can't give.
async fn offer(call: &Call, guild_id: &str, message_id: &str) -> Result<Option<Offer>, Failed> {
    let db = &call.engine.db;
    let (announced, saved, economy) = tokio::try_join!(
        search!(announcement::Entity => MessageId eq message_id, GuildId eq guild_id).first(db),
        search!(config::Entity => GuildId eq guild_id).first(db),
        Economy::of(&call.engine, guild_id),
    )?;
    let Some(announced) = announced else {
        return refuse(call, "bday_gift_closed").await;
    };
    if !saved.is_some_and(|saved| saved.member_gifts) || !economy.is_on {
        return refuse(call, "bday_gift_off").await;
    }
    let celebrated = announced.user_ids.unwrap_or_default();
    let mut recipients = celebrated.clone();
    recipients.retain(|user_id| *user_id != call.user_id);
    if recipients.is_empty() {
        return refuse(call, "bday_gift_self").await;
    }
    Ok(Some(Offer {
        celebrated,
        recipients,
        economy,
    }))
}

async fn refuse(call: &Call, name: &str) -> Result<Option<Offer>, Failed> {
    tell(call, said(call.lang, name)).await?;
    Ok(None)
}

/// Asks how many coins, and for whom when several are celebrated.
pub async fn open(call: &ComponentCall) -> Result<(), Failed> {
    let (Some(guild_id), Some(message)) = (celebrating_server(call).await?, &call.message) else {
        return Ok(());
    };
    let message_id = message.id.to_string();
    let Some(offer) = offer(call, guild_id, &message_id).await? else {
        return Ok(());
    };
    let lang = call.lang;
    let mut form = Form::new(
        format!("{FORM}{message_id}"),
        said(lang, "bday_gift_button"),
    );
    let who = said(lang, "bday_gift_recipient");
    if offer.recipients.len() > MOST_CHOICES {
        // Any member can be picked there: the choice is checked once sent.
        form = form.with(who, MenuField::<5>::of_members(RECIPIENT_AMONG_ALL));
    } else if offer.recipients.len() > 1 {
        let choices = choices_among(&call.engine.db, guild_id, &offer.recipients).await;
        form = form.with(who, MenuField::<3>::of_choices(RECIPIENT, choices));
    }
    let amount = TextField::line(AMOUNT).at_most(LONGEST_AMOUNT);
    call.open_form(&form.with(said(lang, "bday_gift_amount"), amount))
        .await
}

async fn choices_among(db: &ADb, guild_id: &str, recipients: &[String]) -> Vec<Choice> {
    let user_ids: Vec<&str> = recipients.iter().map(String::as_str).collect();
    let known = identities::of_members(db, guild_id, &user_ids, PICTURE);
    let known = match tokio::time::timeout(NAMES_WAIT, known).await {
        Ok(Ok(known)) => known,
        Ok(Err(error)) => {
            tracing::warn!(%error, guild_id, "noms des membres fêtés illisibles");
            HashMap::new()
        }
        Err(_) => HashMap::new(),
    };
    let choices = user_ids.into_iter().map(|user_id| {
        let (name, _) = identities::name_and_picture(&known, user_id);
        Choice {
            label: cut_text(name.unwrap_or(user_id), LONGEST_CHOICE).to_string(),
            value: user_id.to_string(),
            ..Choice::default()
        }
    });
    choices.collect()
}

pub async fn sent(call: &FormCall) -> Result<(), Failed> {
    let Some(guild_id) = celebrating_server(call).await? else {
        return Ok(());
    };
    let (db, lang) = (&call.engine.db, call.lang);
    let message_id = call.custom_id.strip_prefix(FORM).unwrap_or_default();
    let Some(offer) = offer(call, guild_id, message_id).await? else {
        return Ok(());
    };

    // Without a menu, there was only one to choose.
    let picked = call
        .chosen(RECIPIENT)
        .or_else(|| call.chosen(RECIPIENT_AMONG_ALL));
    let picked = picked.map_or_else(
        || offer.recipients.first().cloned(),
        |picked| picked.into_iter().next(),
    );
    let receiver_id = picked.filter(|picked| offer.recipients.contains(picked));
    let (Some(receiver_id), Some(amount)) = (receiver_id, amount_in(call)) else {
        return tell(call, said(lang, "bday_gift_invalid")).await;
    };

    let transfer = Transfer {
        giver_id: &call.user_id,
        receiver_id: &receiver_id,
        amount,
    };
    let moved = offer
        .economy
        .transfer(&call.engine, guild_id, &transfer, lang);
    if let Some(why) = moved.await? {
        return tell(call, why).await;
    }
    note(db, message_id, &transfer).await;

    // For who gives alone: a message for each gift would fill the channel.
    let (amount, mention) = (amount.to_string(), format!("<@{receiver_id}>"));
    let currency = offer.economy.currency.as_str();
    let values = [
        ("user", mention.as_str()),
        ("amount", amount.as_str()),
        ("currency", currency),
    ];
    let told = tell(call, said_with(lang, "bday_gift_sent", &values)).await;
    // The coins are gone whatever becomes of the answer.
    count_on_button(call, offer.celebrated).await;
    tell_receiver(call, guild_id, &receiver_id, &amount, currency).await;
    told
}

/// Digits alone, and more than zero.
fn amount_in(call: &FormCall) -> Option<i32> {
    let written = call.text(AMOUNT)?.trim();
    let is_number = written.len() <= usize::from(LONGEST_AMOUNT)
        && written.bytes().all(|digit| digit.is_ascii_digit());
    let amount: i32 = written.parse().ok().filter(|_| is_number)?;
    Some(amount).filter(|amount| *amount > 0)
}

/// Keeps the gift, for the count on the button. The coins are already given.
async fn note(db: &ADb, message_id: &str, given: &Transfer<'_>) {
    let row = gift::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        message_id: Set(message_id.to_string()),
        giver_id: Set(given.giver_id.to_string()),
        recipient_id: Set(given.receiver_id.to_string()),
        amount: Set(given.amount),
        created_at: Set(now()),
    };
    if let Err(error) = gift::Entity::insert(row).exec_without_returning(db).await {
        tracing::warn!(%error, message_id, "cadeau d'anniversaire non compté");
    }
}

async fn count_on_button(call: &FormCall, celebrated: Vec<String>) {
    let Some(message) = &call.message else {
        return;
    };
    let parts = match counted_again(&call.engine.db, message, call.lang).await {
        Ok(Some(parts)) => parts,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%error, "cadeaux d'anniversaire non comptés");
            return;
        }
    };
    let written = Message::components(parts).notifying(Mentions::Only {
        users: celebrated,
        roles: Vec::new(),
    });
    let (channel_id, message_id) = (message.channel_id.to_string(), message.id.to_string());
    if let Err(error) = messages::edit(&channel_id, &message_id, &written).await {
        tracing::warn!(%error, message_id, "compteur de cadeaux non mis à jour");
    }
}

/// In private, with the name the server knows the giver under.
async fn tell_receiver(
    call: &FormCall,
    guild_id: &str,
    receiver_id: &str,
    amount: &str,
    currency: &str,
) {
    let found = tokio::try_join!(
        server::server(guild_id),
        server::member(guild_id, receiver_id)
    );
    let Ok((server, member)) = found else {
        return;
    };
    let (Some(server), Some(_)) = ((*server).as_ref(), (*member).as_ref()) else {
        return;
    };
    let values = [
        ("giver", call.shown_name()),
        ("amount", amount),
        ("currency", currency),
        ("server", server.name.as_str()),
    ];
    let text = said_with(call.lang, "bday_gift_received", &values);
    write_to(receiver_id, &server.name, text, call.lang).await;
}
