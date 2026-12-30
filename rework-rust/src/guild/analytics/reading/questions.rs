//! `POST /analytics/ask`: counts a question asked to the statistics. The
//! free plan has a few each month for the whole server.
use runique::prelude::serde_json::json;
use runique::sea_orm::{Condition, TransactionTrait};
use runique::{
    prelude::*,
    translation::{t, tf},
};
use sea_query::ExprTrait;

use crate::{enter, is_on_free_plan};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_measures::analytics_ask_usage::{ActiveModel, Column, Entity};
use guild_core::{access::Own, network::data_server};

/// The questions of a month on the free plan.
const FREE_QUESTIONS: i32 = 3;

pub async fn count(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = enter(db, &member).await?;
    // A write like any other of the section: without managing the server,
    // it takes the right to configure it.
    if !member.access.can_manage_settings() && !rights.can_configure {
        let why = t("api.admins_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    if !is_on_free_plan(db, &member.guild_id).await? {
        return Ok(Json(json!({ "used": null, "limit": null })).into_response());
    }

    // The servers of a network share the count.
    let data_id = data_server(db, &member.guild_id).await;
    let month = Utc::now().format("%Y-%m").to_string();
    let transaction = db.begin().await?;
    Entity::insert_many([ActiveModel {
        guild_id: Set(data_id.clone()),
        month_key: Set(month.clone()),
        count: Set(0),
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(&transaction)
    .await?;
    let this_month = || {
        Condition::all()
            .add(Column::GuildId.eq(data_id.as_str()))
            .add(Column::MonthKey.eq(month.as_str()))
    };
    Entity::update_many()
        .col_expr(Column::Count, Expr::col(Column::Count).add(1))
        .filter(this_month())
        .exec(&transaction)
        .await?;
    let used: Option<i32> = Entity::find()
        .select_only()
        .column(Column::Count)
        .filter(this_month())
        .into_tuple()
        .one(&transaction)
        .await?;
    transaction.commit().await?;
    let used = used.unwrap_or(1);

    forget_server_at_once(&engine, &member.guild_id).await;
    if used > FREE_QUESTIONS {
        let message = tf("api.analytics_questions_limit", &[FREE_QUESTIONS]);
        return Err(Failure::Refused(
            StatusCode::PAYMENT_REQUIRED,
            json!({ "error": "plan_required", "message": message }),
        ));
    }
    Ok(Json(json!({ "used": used, "limit": FREE_QUESTIONS })).into_response())
}
