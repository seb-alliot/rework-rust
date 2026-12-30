//! `POST /tutoring/periods`: a new tutoring, and the list of its missions.
use runique::prelude::serde_json::Value;
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::told;
use crate::{
    Doing, enter, note,
    objectives::pole_sent,
    tutoring_changes::{
        LONGEST_GRADE, days_sent, mentor_sent, non_empty_text, refused, unlockable,
    },
    tutoring_sheet::{Entered, Role, answer, staff_name},
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::cut_text;
use entities_team::{staff_member, testing_period as period};
use guild_core::{
    access::{InGuild, Own},
    language,
    network::data_server_of,
};
use guild_doing_lists as doing_lists;
use guild_staff_file::{NewTrial, Team, open_trial};

/// `POST /tutoring/periods`: a newcomer, their tutor, how long and what it aims at.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, &member, Doing::Managing).await?;
    let wanted = body.get("staffMemberId").and_then(Value::as_str);
    let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let newcomer = search!(staff_member::Entity =>
        Id eq wanted.unwrap_or_default(), GuildId eq staff_data_id)
    .into_select()
    .select_only()
    .column(staff_member::Column::Id)
    .into_tuple::<String>()
    .one(db)
    .await?;
    let Some(newcomer) = newcomer else {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.tutoring_newcomer_invalid",
        ));
    };
    let mentor = body.get("mentorId").filter(|sent| sent.is_string());
    let mentor = mentor_sent(db, guild_id, &newcomer, mentor.unwrap_or(&Value::Null)).await?;
    let pole_id = pole_sent(db, guild_id, body.get("hierarchyId")).await?;
    let unlocks = match body.get("unlockFeatureKeys") {
        Some(sent) => Some(unlockable(db, guild_id, sent).await?),
        None => None,
    };
    let days = body.get("plannedDurationDays").and_then(days_sent);
    let target_grade = non_empty_text(body.get("targetGrade"), LONGEST_GRADE);

    let team = Team::of(&engine, guild_id).await;
    let trial = NewTrial {
        member: &newcomer,
        mentor: mentor.as_deref(),
        days: days.unwrap_or(NewTrial::USUAL_DAYS),
        target_grade: target_grade.as_deref(),
        pole_id: pole_id.as_deref(),
        unlocks,
        is_only_one: true,
    };
    let tutoring = open_trial(&team, trial).await?;
    let entered = Entered {
        newcomer_name: staff_name(db, &tutoring.staff_user_id).await?,
        data_id,
        tutoring,
        role: Role::Manager,
    };
    let details = format!("Tutorat de {}.", entered.newcomer_name);
    note(db, &member, "Création tutorat", &details).await;
    if body.get("withMissions") == Some(&Value::Bool(true)) {
        open_list(db, &member, &entered).await?;
    }
    told(&engine, guild_id).await;
    let answer = answer(db, &entered).await?;
    Ok((StatusCode::CREATED, answer).into_response())
}

/// Opens the list of the missions of a tutoring that has none.
pub(crate) async fn open_list(
    db: &ADb,
    member: &InGuild,
    entered: &Entered,
) -> Result<(), Failure> {
    let lang = language::spoken_on(db, &member.guild_id).await;
    let name = lang.format("defaults.tutoring_board_name", &[&entered.newcomer_name]);
    let board = doing_lists::NewBoard {
        name: cut_text(&name, doing_lists::LONGEST_BOARD_NAME).to_string(),
        description: &lang.get("defaults.tutoring_board_description"),
        wanted_keys: [format!("T{}", entered.newcomer_name), "TUTO".to_string()],
        created_by_id: &member.session.user_id,
        lang,
    };
    let transaction = db.begin().await?;
    let list = doing_lists::open_board(&transaction, &entered.data_id, board).await?;
    period::ActiveModel {
        id: Set(entered.tutoring.id.clone()),
        doing_list_id: Set(Some(list.id)),
        ..Default::default()
    }
    .update(&transaction)
    .await?;
    transaction.commit().await?;
    Ok(())
}
