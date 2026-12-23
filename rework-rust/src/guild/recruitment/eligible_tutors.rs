//! `…/recruitment/tutors`: the members of the staff a newcomer can be
//! entrusted to.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::Condition;

use crate::{
    common::response::Failure,
    entities::{staff_member, staff_role as grade},
    guild::{
        absences::rows,
        access::InGuild,
        recruitment_forms::{Doing, enter},
    },
};

/// The lowest level of a grade whose holders may tutor.
const LOWEST_TUTORING_LEVEL: i32 = 2;

/// `GET /recruitment/tutors`: the staff holding a grade high enough, and
/// those named tutors, sorted by grade. Nobody while no grade is high enough.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let grades: Vec<String> = grade::Entity::find()
        .select_only()
        .column(grade::Column::Name)
        .filter(grade::Column::GuildId.eq(data_id.as_str()))
        .filter(grade::Column::Enabled.eq(true))
        .filter(grade::Column::Level.gte(LOWEST_TUTORING_LEVEL))
        .into_tuple()
        .all(db)
        .await?;
    if grades.is_empty() {
        return Ok(Json(json!({ "tutors": [] })).into_response());
    }
    let tutors = staff_member::Entity::find()
        .filter(staff_member::Column::GuildId.eq(data_id))
        .filter(
            Condition::any()
                .add(staff_member::Column::Grade.is_in(grades))
                .add(staff_member::Column::IsTutor.eq(true)),
        )
        .order_by_asc(staff_member::Column::Grade)
        .all(db)
        .await?;
    let tutors: Vec<Value> = tutors.iter().map(rows::staff_member).collect();
    Ok(Json(json!({ "tutors": tutors })).into_response())
}
