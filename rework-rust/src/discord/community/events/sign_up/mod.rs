//! Signing up to an event, and leaving it.
pub mod reminders;
pub mod teams;
pub mod tournament;

mod form_fields;

use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::{ActiveValue::Unchanged, Condition, DatabaseTransaction, TransactionTrait},
};

use super::{ANSWERED_FORM, LEAVE, SIGN_UP, after, event_of, tell};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::{data_server::data_server_of, list_columns::ListColumn, named_lock};
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
};
use base_web::response::Failure;
use base_writing::sent_values::text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::{Call, ComponentCall, FormCall},
};
use entities_community_life::{
    custom_event_registration::{self as registration, ActiveModel, Column, Entity, Model},
    event::{self, EventType},
};
use entities_questionnaires::custom_form as form;
use guild_custom_forms::{answered::take_on_discord, closure};
use guild_events::sign_up_settings::{SignUpSettings, is_over};

const NO_FORM: &str = "none";

/// What became of a request to sign up.
enum SignedUp {
    Now { count: u64, most: i64 },
    Already,
    Closed(String),
}

pub async fn start(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    let db = &call.engine.db;
    let event = event_of(db, guild_id, after(&call.custom_id, SIGN_UP)).await?;
    let event = match event {
        Some(event) if event.kind == EventType::Tournament => {
            return tournament::start(call, &event).await;
        }
        Some(event) if event.kind == EventType::Custom => event,
        _ => return tell(call, "❌ Evenement introuvable.").await,
    };
    let settings = SignUpSettings::of(event.config.as_ref());
    // Who is in a team, or invited in one, is told so before « full ».
    if settings.team_size > 1 && teams::show(call, &event).await? {
        return Ok(());
    }
    let captain = own_sign_up(db, &event.id, &call.user_id).await?;
    let count = match captain {
        Some(_) => 0,
        None => {
            search!(Entity => EventId eq event.id.as_str())
                .count(db)
                .await?
        }
    };
    if let Some(why) = settings.why_closed(&event, count) {
        return tell(call, why).await;
    }
    if captain.is_some() {
        return reply(call, &event, SignedUp::Already).await;
    }

    // Told before the form opens: the place is checked again once it is sent.
    if let Some(asked) = form_of(db, &event).await? {
        if let Some(why) = closure::why_closed(db, &asked, &call.lang).await? {
            return tell(call, why).await;
        }
        let opened = form_fields::form(&asked, &event.id, call.lang);
        return call.open_form(&opened).await;
    }
    sign_up_at_once(call, &event).await
}

/// Without a form to fill.
async fn sign_up_at_once(call: &Call, event: &event::Model) -> Result<(), Failed> {
    match take_place(call, event, None).await {
        Ok(signed_up) => {
            announce_new(call, event, &signed_up);
            reply(call, event, signed_up).await
        }
        Err(error) => {
            tracing::error!(%error, event_id = %event.id, "inscription non enregistrée");
            tell(call, said(call.lang, "y2_cf_register_failed")).await
        }
    }
}

async fn form_of(db: &ADb, event: &event::Model) -> Result<Option<form::Model>, DbErr> {
    match &event.form_id {
        Some(form_id) => {
            search!(form::Entity => Id eq form_id.as_str())
                .first(db)
                .await
        }
        None => Ok(None),
    }
}

/// The answers of a form opened over Discord, with or without an event to sign up to.
pub async fn take_form(call: &FormCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let db = &call.engine.db;
    let sent = after(&call.custom_id, ANSWERED_FORM);
    let (form_id, event_id) = sent.split_once(':').unwrap_or((sent, NO_FORM));
    let answers = form_fields::answers(call);
    let data_id = data_server_of(db, guild_id, form::Entity).await;
    let asked = search!(form::Entity => Id eq form_id, GuildId eq data_id)
        .first(db)
        .await?;

    // The place first: an event that is full doesn't leave a form filled for nothing.
    let mut signed_up = None;
    if !event_id.is_empty() && event_id != NO_FORM {
        let Some(event) = event_of(db, guild_id, event_id).await? else {
            return tell(
                call,
                said(call.lang, "y5_customEventRegistration_not_found"),
            )
            .await;
        };
        let kept = asked.is_some().then(|| answers.clone());
        let taken = take_place(call, &event, kept).await?;
        if !matches!(taken, SignedUp::Now { .. }) {
            return reply(call, &event, taken).await;
        }
        signed_up = Some((event, taken));
    }
    if let Some(asked) = asked
        && let Some(member) = call.described_member()
        && let Err(failure) = take_on_discord(&call.engine, asked, &member.user, answers).await
    {
        if let Some((event, _)) = &signed_up {
            remove_captain(db, &event.id, &call.user_id).await?;
        }
        return match failure {
            Failure::Refused(_, why) => tell(call, format!("⚠️ {}", text(why.get("error")))).await,
            failure => Err(failure.into()),
        };
    }
    match signed_up {
        Some((event, taken)) => {
            announce_new(call, &event, &taken);
            reply(call, &event, taken).await
        }
        None => tell(call, said(call.lang, "y2_cf_registered")).await,
    }
}

/// Opens a transaction under which every change of who signed up to the event is made:
/// two members don't take the same last place.
async fn begin(db: &ADb, event_id: &str) -> Result<DatabaseTransaction, DbErr> {
    let transaction = db.begin().await?;
    named_lock::hold(&transaction, format!("event-registration:{event_id}")).await?;
    Ok(transaction)
}

/// Whether the member signed up, alone, as a captain or as a teammate.
fn among(event_id: &str, user_id: &str) -> Select<Entity> {
    let in_team = Condition::any()
        .add(Column::UserId.eq(user_id))
        .add(Column::TeamMemberIds.holds(user_id));
    search!(Entity => EventId eq event_id)
        .into_select()
        .filter(in_team)
}

async fn own_sign_up<C: ConnectionTrait>(
    db: &C,
    event_id: &str,
    user_id: &str,
) -> Result<Option<Model>, DbErr> {
    search!(Entity => EventId eq event_id, UserId eq user_id)
        .into_select()
        .one(db)
        .await
}

/// Signs the member up, when there is still a place.
async fn take_place(
    call: &Call,
    event: &event::Model,
    answers: Option<Value>,
) -> Result<SignedUp, DbErr> {
    let transaction = begin(&call.engine.db, &event.id).await?;
    if among(&event.id, &call.user_id)
        .one(&transaction)
        .await?
        .is_some()
    {
        return Ok(SignedUp::Already);
    }
    let count = search!(Entity => EventId eq event.id.as_str())
        .into_select()
        .count(&transaction)
        .await?;
    let settings = SignUpSettings::of(event.config.as_ref());
    let is_custom = event.kind == EventType::Custom;
    let why_closed = if is_custom {
        settings.why_closed(event, count)
    } else {
        // Checked before the form opened, others came since.
        let why = guild_events::tournament::sign_ups::why_closed(&transaction, event, &call.lang);
        why.await?.map(|why| format!("❌ {why}"))
    };
    if let Some(why) = why_closed {
        return Ok(SignedUp::Closed(why));
    }
    let new = ActiveModel {
        form_data: Set(answers),
        ..line_of(call, event)
    };
    new.insert(&transaction).await?;
    transaction.commit().await?;
    Ok(SignedUp::Now {
        count: count + 1,
        most: if is_custom { settings.most_entries } else { 0 },
    })
}

/// The member on the list of the event.
fn line_of(call: &Call, event: &event::Model) -> ActiveModel {
    ActiveModel {
        event_id: Set(event.id.clone()),
        guild_id: Set(event.guild_id.clone()),
        user_id: Set(call.user_id.clone()),
        username: Set(Some(call.user.name.clone())),
        user_tag: Set(Some(call.user_tag())),
        ..Default::default()
    }
}

/// Has the automations know of a new one, once it is final.
fn announce_new(call: &Call, event: &event::Model, signed_up: &SignedUp) {
    let (Some(guild_id), SignedUp::Now { count, most }) = (&call.guild_id, signed_up) else {
        return;
    };
    let told = BusinessEvent::EventRegistered {
        event_id: event.id.clone(),
        title: event.title.clone(),
        user_id: call.user_id.clone(),
        registrations: *count,
        max_entries: *most,
    };
    announce(guild_id, &told);
}

async fn reply(call: &Call, event: &event::Model, signed_up: SignedUp) -> Result<(), Failed> {
    let lang = call.lang;
    let is_custom = event.kind == EventType::Custom;
    if !matches!(signed_up, SignedUp::Closed(_))
        && is_custom
        && SignUpSettings::of(event.config.as_ref()).team_size > 1
        && teams::show(call, event).await?
    {
        return Ok(());
    }
    match signed_up {
        SignedUp::Closed(why) => tell(call, why).await,
        SignedUp::Already => {
            let told = said(lang, "y5_customEventRegistration_already");
            let mut message = Message::text(told);
            // The board of a tournament depends on who is in: only the staff takes one out.
            if is_custom {
                let label = said(lang, "y5_customEventRegistration_unregister_button");
                let leave = leave_button(&event.id, label);
                message = message.with_components(vec![Component::buttons(vec![leave])]);
            }
            call.answer_privately(&message).await
        }
        SignedUp::Now { count, most } => {
            let mut told = said(lang, "y5_customEventRegistration_registered");
            if most > 0 {
                let values = [("count", &*count.to_string()), ("max", &*most.to_string())];
                let seats = said_with(lang, "y5_customEventRegistration_seats", &values);
                told.push_str(&seats);
            }
            tell(call, told).await
        }
    }
}

fn leave_button(event_id: &str, label: String) -> Button {
    Button::new(Style::Danger, format!("{LEAVE}{event_id}"), label)
}

async fn remove_captain<C: ConnectionTrait>(
    db: &C,
    event_id: &str,
    user_id: &str,
) -> Result<bool, DbErr> {
    let removed = Entity::delete_many()
        .filter(Column::EventId.eq(event_id))
        .filter(Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    Ok(removed.rows_affected > 0)
}

/// The button to leave only acts for who presses it.
pub async fn leave(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.update_later().await?;
    let db = &call.engine.db;
    let event = event_of(db, guild_id, after(&call.custom_id, LEAVE)).await?;
    let event = event.filter(|event| event.kind == EventType::Custom);
    let key = match event {
        None => "not_found",
        Some(event) if is_over(&event) => "ended",
        Some(event) if left(db, &event.id, &call.user_id).await? => "unregistered",
        Some(_) => "was_not_registered",
    };
    let told = said(call.lang, &format!("y5_customEventRegistration_{key}"));
    call.update(Message::text(told).with_components(Vec::new()))
        .await
}

/// The captain leaves with the whole team; a teammate only frees their place.
async fn left(db: &ADb, event_id: &str, user_id: &str) -> Result<bool, DbErr> {
    let transaction = begin(db, event_id).await?;
    let mut has_left = remove_captain(&transaction, event_id, user_id).await?;
    if !has_left && let Some(team) = among(event_id, user_id).one(&transaction).await? {
        let mates = teams::without(team.team_member_ids.as_deref(), user_id);
        let change = registration::ActiveModel {
            id: Unchanged(team.id),
            team_member_ids: Set(Some(mates)),
            ..Default::default()
        };
        change.update(&transaction).await?;
        has_left = true;
    }
    transaction.commit().await?;
    Ok(has_left)
}
