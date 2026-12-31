//! Signing up to a quick tournament, alone or as a team with its name and its mates.
use runique::{prelude::*, translation::Lang};
use sea_query::{ExprTrait, Func};

use super::{begin, form_fields, form_of, line_of, sign_up_at_once, teams};
use crate::{TOURNAMENT_TEAM, after, event_of, mention, tell};
use base_discord::requests::messages::Message;
use base_web::response::Failure;
use base_writing::sent_values::{length, text};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::forms::{Form, MenuField, TextField},
    sending::calls::{ComponentCall, FormCall},
};
use entities_community_life::{
    custom_event_registration::{ActiveModel, Column, Entity},
    event::{self, EventType},
};
use entities_questionnaires::custom_form as form;
use guild_custom_forms::{answered::take_on_discord, closure};
use guild_events::tournament::sign_ups::{team_size, why_closed};

const TEAM_NAME: &str = "team_name";
const TEAM_MEMBERS: &str = "team_members";
const SHORTEST_NAME: usize = 2;
const LONGEST_NAME: u16 = 40;
/// A form of Discord has five fields: the team takes two.
const MOST_QUESTIONS: usize = 3;

pub async fn start(call: &ComponentCall, event: &event::Model) -> Result<(), Failed> {
    let db = &call.engine.db;
    if let Some(why) = why_closed(db, event, &call.lang).await? {
        return tell(call, format!("❌ {why}")).await;
    }
    let asked = form_of(db, event).await?;
    if let Some(asked) = &asked
        && let Some(why) = closure::why_closed(db, asked, &call.lang).await?
    {
        return tell(call, why).await;
    }
    let size = team_size(event);
    if size > 1 {
        let opened = team_form(event, size - 1, asked.as_ref(), call.lang);
        return call.open_form(&opened).await;
    }
    match asked {
        Some(asked) => {
            let opened = form_fields::form(&asked, &event.id, call.lang);
            call.open_form(&opened).await
        }
        None => sign_up_at_once(call, event).await,
    }
}

fn team_form(event: &event::Model, mates: i32, asked: Option<&form::Model>, lang: Lang) -> Form {
    let name = TextField::line(TEAM_NAME)
        .at_least(SHORTEST_NAME as u16)
        .at_most(LONGEST_NAME);
    let label = match mates {
        1 => said(lang, "x6_tourn_modal_mate"),
        _ => said_with(
            lang,
            "x6_tourn_modal_mates",
            &[("count", &mates.to_string())],
        ),
    };
    let members = MenuField::of_members(TEAM_MEMBERS).exactly(u8::try_from(mates).unwrap_or(1));
    let opened = Form::new(
        format!("{TOURNAMENT_TEAM}{}", event.id),
        said(lang, "x6_tourn_modal_title"),
    )
    .with(said(lang, "x6_tourn_modal_team_name"), name)
    .with(label, members);
    let questions = asked.map(|asked| form_fields::questions(&asked.structure, MOST_QUESTIONS));
    form_fields::with_questions(opened, questions.unwrap_or_default())
}

pub async fn take_team(call: &FormCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let event = event_of(
        &call.engine.db,
        guild_id,
        after(&call.custom_id, TOURNAMENT_TEAM),
    );
    let event = event.await?;
    let told = match event.filter(|event| event.kind == EventType::Tournament) {
        Some(event) => signed_up(call, &event).await?,
        None => said(call.lang, "x6_tourn_not_found_x"),
    };
    call.edit_answer(&Message::text(told)).await
}

/// Signs the team up; gives what the captain is told of it, or why not.
async fn signed_up(call: &FormCall, event: &event::Model) -> Result<String, Failed> {
    let lang = call.lang;
    let name = call.text(TEAM_NAME).unwrap_or_default().trim();
    if length(name) < SHORTEST_NAME {
        return Ok(said(lang, "x6_tourn_team_name_short"));
    }
    let chosen = call.chosen(TEAM_MEMBERS).unwrap_or_default();
    if call.has_bot_among(&chosen) {
        return Ok(said(lang, "x6_tourn_team_no_bot"));
    }
    let mates = teams::without(Some(&chosen), &call.user_id);
    let needed = team_size(event) - 1;
    if i32::try_from(mates.len()) != Ok(needed) {
        let values = [("count", &*needed.to_string())];
        return Ok(said_with(lang, "x6_tourn_team_mates_needed", &values));
    }

    // Held until the team is written: two of them don't take the same name nor the last
    // place.
    let db = &call.engine.db;
    let transaction = begin(db, &event.id).await?;
    if let Some(why) = why_closed(&transaction, event, &lang).await? {
        return Ok(format!("❌ {why}"));
    }
    let same_name = Func::lower(Expr::col(Column::TeamName)).eq(name.to_lowercase());
    let named = search!(Entity => EventId eq event.id.as_str())
        .into_select()
        .filter(same_name)
        .one(&transaction)
        .await?;
    if named.is_some() {
        return Ok(said(lang, "x6_tourn_team_name_taken"));
    }
    let mut people = mates.clone();
    people.push(call.user_id.clone());
    let present = teams::among_any(&event.id, &people);
    if present.one(&transaction).await?.is_some() {
        return Ok(said(lang, "x6_tourn_team_already_in"));
    }

    let mut answers = form_fields::answers(call);
    if let Some(answers) = answers.as_object_mut() {
        answers.remove(TEAM_NAME);
    }
    let has_answers = answers
        .as_object()
        .is_some_and(|answers| !answers.is_empty());
    let new = ActiveModel {
        team_name: Set(Some(name.to_string())),
        team_member_ids: Set(Some(mates.clone())),
        form_data: Set(has_answers.then(|| answers.clone())),
        ..line_of(call, event)
    };
    new.insert(&transaction).await?;
    // The form last: refused, the team isn't written either.
    if let Some(asked) = form_of(db, event).await?
        && let Some(member) = call.described_member()
    {
        if let Some(answers) = answers.as_object_mut() {
            answers.insert(TEAM_NAME.to_string(), name.into());
        }
        match take_on_discord(&call.engine, asked, &member.user, answers).await {
            Ok(()) => {}
            Err(Failure::Refused(_, why)) => return Ok(text(why.get("error")).to_string()),
            Err(failure) => return Err(failure.into()),
        }
    }
    transaction.commit().await?;
    let mates: Vec<String> = mates.iter().map(|id| mention(id)).collect();
    let values = [("team", name), ("mates", &*mates.join(", "))];
    Ok(said_with(lang, "x6_tourn_team_registered", &values))
}
