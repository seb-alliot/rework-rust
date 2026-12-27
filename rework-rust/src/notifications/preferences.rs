//! `/api/dashboard/notifications/preferences`: where each family of
//! notifications reaches the member, on all their servers.
use runique::prelude::*;
use runique::translation::t;
use sea_query::OnConflict;

use super::{CATEGORIES, is_category};
use base_auth::signed_in::SignedIn;
use base_database::db::now;
use base_web::{
    request::JsonBody,
    response::{Failure, json_error},
};
use entities_settings::notification_preference::{ActiveModel, Column, Entity};

#[derive(Serialize, Deserialize)]
struct Preference {
    category: String,
    dashboard: bool,
    /// Private messages on Discord.
    dm: bool,
    /// A daily summary instead of the private messages.
    digest: bool,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let saved: Vec<(String, bool, bool, bool)> =
        search!(Entity => UserId eq session.user_id.as_str())
            .into_select()
            .select_only()
            .columns([
                Column::Category,
                Column::Dashboard,
                Column::Dm,
                Column::Digest,
            ])
            .into_tuple()
            .all(&engine.db)
            .await?;
    let categories = CATEGORIES.map(|category| {
        let saved = saved.iter().find(|(saved, ..)| saved == category);
        Preference {
            category: category.to_string(),
            dashboard: saved.is_none_or(|(_, dashboard, ..)| *dashboard),
            dm: saved.is_none_or(|(.., dm, _)| *dm),
            digest: saved.is_some_and(|(.., digest)| *digest),
        }
    });
    Ok(Json(serde_json::json!({ "categories": categories })).into_response())
}

pub async fn save_preferences(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let asked = serde_json::from_value::<Preference>(body)
        .ok()
        .filter(|asked| is_category(&asked.category));
    let Some(mut preference) = asked else {
        return Ok(json_error(
            StatusCode::BAD_REQUEST,
            &t("api.preference_invalid"),
        ));
    };
    preference.digest &= preference.dm;

    Entity::insert(ActiveModel {
        user_id: Set(session.user_id.clone()),
        category: Set(preference.category.clone()),
        dashboard: Set(preference.dashboard),
        dm: Set(preference.dm),
        digest: Set(preference.digest),
        updated_at: Set(now()),
    })
    .on_conflict(
        OnConflict::columns([Column::UserId, Column::Category])
            .update_columns([
                Column::Dashboard,
                Column::Dm,
                Column::Digest,
                Column::UpdatedAt,
            ])
            .to_owned(),
    )
    .exec_without_returning(&engine.db)
    .await?;
    Ok(Json(preference).into_response())
}
