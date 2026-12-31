//! The teams of an event: the captain holds the place and invites mates, who answer from
//! the private message they got or, theirs being closed, from the button to sign up.
use runique::{
    prelude::*,
    sea_orm::{ActiveValue::Unchanged, Condition, DatabaseTransaction},
    translation::Lang,
};

use super::{among, begin, leave_button, own_sign_up};
use crate::{INVITATION, PICK_MATES, after, event_of, mention, tell};
use base_database::list_columns::ListColumn;
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
    menus::{Asked, Menu},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::{Call, ComponentCall},
};
use entities_community_life::{
    custom_event_registration::{ActiveModel, Column, Entity, Model},
    event,
};
use guild_core::language::spoken_on;
use guild_events::sign_up_settings::{SignUpSettings, is_over};
use member_notifications::{
    kinds::EVENT_TEAM,
    sending::{DmButton, Notice, Severity, Ways, send_or_log, send_or_why},
};

fn mentions<'a>(user_ids: impl IntoIterator<Item = &'a String>) -> String {
    let named = user_ids.into_iter().map(|id| mention(id));
    named.collect::<Vec<_>>().join(", ")
}

/// The list without the member.
pub fn without(user_ids: Option<&[String]>, user_id: &str) -> Vec<String> {
    let others = user_ids.unwrap_or_default().iter();
    others.filter(|id| *id != user_id).cloned().collect()
}

fn mates(team: &Model) -> &[String] {
    team.team_member_ids.as_deref().unwrap_or_default()
}

fn invited(team: &Model) -> &[String] {
    team.pending_member_ids.as_deref().unwrap_or_default()
}

/// How many mates a captain may have.
fn most_mates(event: &event::Model) -> usize {
    let size = SignUpSettings::of(event.config.as_ref()).team_size;
    usize::try_from(size - 1).unwrap_or(0)
}

/// The two answers to an invitation: their name, their text, and whether it is accepted.
fn invitation_answers(team_id: &str, lang: Lang) -> [(String, String, bool); 2] {
    let answer = |verdict: &str, key: &str, accepts: bool| {
        let name = format!("{INVITATION}{verdict}:{team_id}");
        (name, said(lang, key), accepts)
    };
    [
        answer("yes", "evt_team_accept", true),
        answer("no", "evt_team_decline", false),
    ]
}

fn invitation(captain_id: &str, title: &str, lang: Lang) -> String {
    let values = [("captain", &*mention(captain_id)), ("title", title)];
    said_with(lang, "evt_team_invite_body", &values)
}

/// Shows the member their team, or the invitation that waits for them; `false` when they
/// have neither.
pub async fn show(call: &Call, event: &event::Model) -> Result<bool, Failed> {
    let db = &call.engine.db;
    let lang = call.lang;
    let team = among(&event.id, &call.user_id).one(db).await?;
    let Some(team) = team else {
        let waiting = search!(Entity => EventId eq event.id.as_str())
            .into_select()
            .filter(Column::PendingMemberIds.holds(&call.user_id))
            .one(db)
            .await?;
        let Some(waiting) = waiting else {
            return Ok(false);
        };
        let answers = invitation_answers(&waiting.id, lang);
        let buttons = answers.map(|(name, label, accepts)| {
            let style = if accepts {
                Style::Success
            } else {
                Style::Secondary
            };
            Button::new(style, name, label)
        });
        let told = invitation(&waiting.user_id, &event.title, lang);
        let message = Message::text(told).with_components(vec![Component::buttons(buttons.into())]);
        call.answer_privately(&message).await?;
        return Ok(true);
    };

    let size = most_mates(event) + 1;
    let present = mates(&team).len() + 1;
    let members = mentions([&team.user_id].into_iter().chain(mates(&team)));
    let values = [
        ("count", &*present.to_string()),
        ("size", &*size.to_string()),
        ("members", &*members),
    ];
    let mut lines = vec![said_with(lang, "evt_team_state", &values)];
    if !invited(&team).is_empty() {
        let values = [("members", &*mentions(invited(&team)))];
        lines.push(said_with(lang, "evt_team_pending", &values));
    }
    let mut parts = Vec::new();
    let free = size.saturating_sub(present);
    if team.user_id == call.user_id && free > 0 {
        lines.push(said(lang, "evt_team_pick_hint"));
        let name = format!("{PICK_MATES}{}", event.id);
        parts.push(Component::menu(Menu::of_members(Asked {
            most: u8::try_from(free).unwrap_or(1),
            ..Asked::one(name, said(lang, "evt_team_pick"))
        })));
    }
    let leave = leave_button(&event.id, said(lang, "evt_team_leave"));
    parts.push(Component::buttons(vec![leave]));
    let message = Message::text(lines.join("\n")).with_components(parts);
    call.answer_privately(&message).await?;
    Ok(true)
}

/// What the choice of a captain changed.
struct Picked {
    team_id: String,
    title: String,
    added: Vec<String>,
    /// Already in another team.
    refused: Vec<String>,
}

/// The mates a captain chooses take the place of the invitations without an answer.
pub async fn pick_mates(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let lang = call.lang;
    let event_id = after(&call.custom_id, PICK_MATES);
    let is_bot = |id: &String| call.has_bot_among(std::slice::from_ref(id));
    let chosen = call.values.iter();
    let chosen = chosen.filter(|id| **id != call.user_id && !is_bot(id));
    let chosen: Vec<String> = chosen.cloned().collect();
    let Some(picked) = invite(call, guild_id, event_id, &chosen).await? else {
        return tell(call, said(lang, "evt_team_closed")).await;
    };

    let title = said(lang, "evt_team_invite_title");
    let body = invitation(&call.user_id, &picked.title, lang);
    let mut unreached = Vec::new();
    for user_id in &picked.added {
        let answers = invitation_answers(&picked.team_id, lang);
        let buttons = answers.map(|(custom_id, label, accepts)| DmButton {
            custom_id,
            label,
            style: if accepts { "SUCCESS" } else { "SECONDARY" },
        });
        let ways = Ways {
            buttons: buttons.into(),
            ..Ways::default()
        };
        let notice = notice(guild_id, user_id, &title, &body);
        if send_or_why(&call.engine.db, notice, ways).await?.is_err() {
            unreached.push(user_id.clone());
        }
    }

    let listed = |key: &str, ids: &[String]| said_with(lang, key, &[("members", &mentions(ids))]);
    let mut lines = vec![if picked.added.is_empty() {
        said(lang, "evt_team_nobody")
    } else {
        listed("evt_team_invited", &picked.added)
    }];
    if !unreached.is_empty() {
        lines.push(listed("evt_team_unreached", &unreached));
    }
    if !picked.refused.is_empty() {
        lines.push(listed("evt_team_taken", &picked.refused));
    }
    call.edit_answer(&Message::text(lines.join("\n"))).await
}

fn notice<'a>(guild_id: &'a str, user_id: &'a str, title: &'a str, message: &'a str) -> Notice<'a> {
    Notice {
        guild_id,
        user_id,
        kind: &EVENT_TEAM,
        title,
        message,
        severity: Severity::Info,
        link: None,
        actor_id: None,
        data: None,
    }
}

/// `None` when the member is no captain there, or the event is over.
async fn invite(
    call: &Call,
    guild_id: &str,
    event_id: &str,
    chosen: &[String],
) -> Result<Option<Picked>, DbErr> {
    let db = &call.engine.db;
    let Some(event) = event_of(db, guild_id, event_id).await? else {
        return Ok(None);
    };
    let transaction = begin(db, event_id).await?;
    let team = own_sign_up(&transaction, event_id, &call.user_id).await?;
    let Some(team) = team.filter(|_| !is_over(&event)) else {
        return Ok(None);
    };
    let refused = taken_among(&transaction, &team, chosen).await?;
    let free = most_mates(&event).saturating_sub(mates(&team).len());
    let pending: Vec<String> = chosen
        .iter()
        .filter(|id| !refused.contains(id) && !mates(&team).contains(id))
        .take(free)
        .cloned()
        .collect();
    let added = pending.iter().filter(|id| !invited(&team).contains(id));
    let added = added.cloned().collect();
    let change = ActiveModel {
        id: Unchanged(team.id.clone()),
        pending_member_ids: Set(Some(pending)),
        ..Default::default()
    };
    change.update(&transaction).await?;
    transaction.commit().await?;
    Ok(Some(Picked {
        team_id: team.id,
        title: event.title,
        added,
        refused,
    }))
}

/// Those of `chosen` who are in another team than `team`.
async fn taken_among(
    transaction: &DatabaseTransaction,
    team: &Model,
    chosen: &[String],
) -> Result<Vec<String>, DbErr> {
    let others = among_any(&team.event_id, chosen)
        .filter(Column::Id.ne(team.id.as_str()))
        .all(transaction)
        .await?;
    let is_taken = |id: &&String| {
        let mut others = others.iter();
        others.any(|other| other.user_id == **id || mates(other).contains(id))
    };
    Ok(chosen.iter().filter(is_taken).cloned().collect())
}

/// The teams of the event one of `user_ids` is in.
pub fn among_any(event_id: &str, user_ids: &[String]) -> Select<Entity> {
    let mut in_team = Condition::any().add(Column::UserId.is_in(user_ids));
    for user_id in user_ids {
        in_team = in_team.add(Column::TeamMemberIds.holds(user_id));
    }
    search!(Entity => EventId eq event_id)
        .into_select()
        .filter(in_team)
}

/// Accepts or refuses, from the private message or the channel.
pub async fn answer_invitation(call: &ComponentCall) -> Result<(), Failed> {
    let Some((verdict, team_id)) = after(&call.custom_id, INVITATION).split_once(':') else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let accepts = verdict == "yes";
    let db = &call.engine.db;
    let known = search!(Entity => Id eq team_id).first(db).await?;
    let event = match &known {
        Some(team) => {
            search!(event::Entity => Id eq team.event_id.as_str())
                .first(db)
                .await?
        }
        None => None,
    };
    let Some(event) = event else {
        return tell(call, said(call.lang, "evt_team_invite_gone")).await;
    };
    // Sent in private, the button has no server: it is the one of the event that speaks.
    let guild_id = event.guild_id.as_str();
    let lang = spoken_on(db, guild_id).await;
    let captain_id = match decide(db, &event, team_id, &call.user_id, accepts).await? {
        Ok(captain_id) => captain_id,
        Err(key) => return tell(call, said(lang, key)).await,
    };

    let title = event.title.as_str();
    let told = if accepts {
        said_with(lang, "evt_team_joined", &[("title", title)])
    } else {
        said(lang, "evt_team_declined")
    };
    tell(call, told).await?;
    let key = if accepts {
        "evt_team_captain_accepted"
    } else {
        "evt_team_captain_declined"
    };
    let values = [("member", &*mention(&call.user_id)), ("title", title)];
    let message = said_with(lang, key, &values);
    let title = said(lang, "evt_team_invite_title");
    let notice = notice(guild_id, &captain_id, &title, &message);
    send_or_log(db, notice, Ways::default()).await;
    Ok(())
}

/// Writes the answer of the member; gives the captain to tell, or the text that says why
/// it is too late.
async fn decide(
    db: &ADb,
    event: &event::Model,
    team_id: &str,
    user_id: &str,
    accepts: bool,
) -> Result<Result<String, &'static str>, DbErr> {
    let transaction = begin(db, &event.id).await?;
    let team = search!(Entity => Id eq team_id)
        .into_select()
        .one(&transaction)
        .await?;
    let is_invited = |team: &Model| invited(team).iter().any(|id| id == user_id);
    let Some(team) = team.filter(is_invited) else {
        return Ok(Err("evt_team_invite_gone"));
    };
    let mut change = ActiveModel {
        id: Unchanged(team.id.clone()),
        pending_member_ids: Set(Some(without(Some(invited(&team)), user_id))),
        ..Default::default()
    };
    if accepts {
        if is_over(event) {
            return Ok(Err("evt_team_closed"));
        }
        if mates(&team).len() >= most_mates(event) {
            return Ok(Err("evt_team_full"));
        }
        if among(&event.id, user_id).one(&transaction).await?.is_some() {
            return Ok(Err("evt_team_already"));
        }
        let mut members = mates(&team).to_vec();
        members.push(user_id.to_string());
        change.team_member_ids = Set(Some(members));
    }
    change.update(&transaction).await?;
    transaction.commit().await?;
    Ok(Ok(team.user_id))
}
