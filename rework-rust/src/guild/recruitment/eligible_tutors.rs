//! `…/recruitment/tutors`: the members of the staff a newcomer can be
//! entrusted to.
use runique::prelude::*;
use runique::sea_orm::{Condition, QueryTrait};

use base_web::response::Failure;
use entities_team::{staff_member, staff_role as grade};
use guild_core::{access::InGuild, network::data_server_of, staff_rows::StaffMember};
use guild_recruitment_forms::{Doing, enter};

/// The lowest level of a grade whose holders may tutor.
const LOWEST_TUTORING_LEVEL: i32 = 2;

/// `GET /recruitment/tutors`: the staff holding a grade high enough, and
/// those named tutors, sorted by grade. Nobody while no grade is high enough.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server_of(db, &member.guild_id, staff_member::Entity).await;
    let high_enough = grade::Entity::find()
        .select_only()
        .column(grade::Column::Name)
        .filter(grade::Column::GuildId.eq(data_id.as_str()))
        .filter(grade::Column::Enabled.eq(true))
        .filter(grade::Column::Level.gte(LOWEST_TUTORING_LEVEL))
        .into_query();
    let tutors = search!(staff_member::Entity => GuildId eq data_id, asc Grade)
        .filter(
            Condition::any()
                .add(staff_member::Column::Grade.in_subquery(high_enough.clone()))
                .add(staff_member::Column::IsTutor.eq(true)),
        )
        .filter(Expr::exists(high_enough))
        .all(db)
        .await?;
    let tutors = tutors.iter().map(StaffMember::from).collect();
    Ok(Json(TutorsAnswer { tutors }).into_response())
}

#[derive(Serialize)]
struct TutorsAnswer<'a> {
    tutors: Vec<StaffMember<'a>>,
}
