//! `/tutoring/items`: what a newcomer has to reach, for every tutoring or
//! for those of one pole and grade.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::{Doing, enter, note, tutoring_changes::non_empty_text};
use base_discord::{rights::bot_rights, server_content::server};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::{IsoDate, is_discord_id};
use entities_team::{
    staff_hierarchy as pole,
    tutoring_item::{ActiveModel, Column, Entity, Model},
};
use guild_core::{
    access::{InGuild, Own},
    language,
    network::data_server_of,
};

const LONGEST_TITLE: usize = 200;
const LONGEST_NAME: usize = 80;
const LONGEST_DESCRIPTION: usize = 1000;
const LONGEST_SECTION: usize = 60;

#[derive(Deserialize)]
pub struct ObjectiveInPath {
    item_id: String,
}

/// An objective as the pages read it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShownObjective<'a> {
    id: &'a str,
    guild_id: &'a str,
    category: &'a str,
    title: &'a str,
    description: Option<&'a str>,
    sort_order: i32,
    hierarchy_id: Option<&'a str>,
    grade: Option<&'a str>,
    grant_role_ids: &'a [String],
    grant_dashboard_section: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
}

impl<'a> From<&'a Model> for ShownObjective<'a> {
    fn from(objective: &'a Model) -> Self {
        Self {
            id: &objective.id,
            guild_id: &objective.guild_id,
            category: &objective.category,
            title: &objective.title,
            description: objective.description.as_deref(),
            sort_order: objective.sort_order,
            hierarchy_id: objective.hierarchy_id.as_deref(),
            grade: objective.grade.as_deref(),
            grant_role_ids: objective.grant_role_ids.as_deref().unwrap_or_default(),
            grant_dashboard_section: objective.grant_dashboard_section.as_deref(),
            created_at: IsoDate(objective.created_at),
            updated_at: IsoDate(objective.updated_at),
        }
    }
}

#[derive(Serialize)]
struct ObjectivesAnswer<'a> {
    items: Vec<ShownObjective<'a>>,
}

#[derive(Serialize)]
struct ObjectiveAnswer<'a> {
    item: ShownObjective<'a>,
}

/// `GET /tutoring/items`, in the order the server gave them.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;

    let objectives = search!(Entity => GuildId eq data_id, asc SortOrder)
        .all(db)
        .await?;
    let items = objectives.iter().map(ShownObjective::from).collect();
    Ok(Json(ObjectivesAnswer { items }).into_response())
}

/// Refuses a role the bot can't give: reaching the objective would then give
/// nothing, without a word. When Discord doesn't answer, the roles are taken
/// as they are.
async fn check_roles(guild_id: &str, role_ids: &[String]) -> Result<(), Failure> {
    if role_ids.is_empty() {
        return Ok(());
    }
    let (asked, bot) = tokio::join!(server::server(guild_id), bot_rights::on_server(guild_id));
    let asked = asked.ok();
    let known = asked.as_deref().and_then(Option::as_ref);
    let (Some(known), Some(bot)) = (known, &bot) else {
        return Ok(());
    };
    let can_be_given = |role_id: &String| {
        let role = known.roles.iter().find(|role| role.id == *role_id);
        role_id != guild_id && role.is_some_and(|role| bot.is_over(role))
    };
    if role_ids.iter().all(can_be_given) {
        Ok(())
    } else {
        let why = t("api.tutoring_role_out_of_reach");
        Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
    }
}

/// The pole `sent`; none for one of another server, or that is gone.
pub(super) async fn pole_sent(
    db: &ADb,
    guild_id: &str,
    sent: Option<&Value>,
) -> Result<Option<String>, DbErr> {
    let wanted = sent.and_then(Value::as_str).filter(|id| !id.is_empty());
    let Some(wanted) = wanted else {
        return Ok(None);
    };
    let data_id = data_server_of(db, guild_id, pole::Entity).await;
    search!(pole::Entity => Id eq wanted, GuildId eq data_id)
        .into_select()
        .select_only()
        .column(pole::Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await
}

/// `POST /tutoring/items`: adds an objective, or changes the one `id` names.
pub async fn save_objective(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Managing).await?;
    let title = non_empty_text(body.get("title"), LONGEST_TITLE).ok_or_else(|| {
        Failure::refused(
            StatusCode::BAD_REQUEST,
            &t("api.tutoring_objective_title_missing"),
        )
    })?;
    let category = match non_empty_text(body.get("category"), LONGEST_NAME) {
        Some(category) => category,
        None => {
            let lang = language::spoken_on(db, &member.guild_id).await;
            lang.get("defaults.tutoring_category").into_owned()
        }
    };
    let changed_id = body.get("id").and_then(Value::as_str);
    if let Some(id) = changed_id {
        let known = search!(Entity => Id eq id, GuildId eq data_id.as_str())
            .count(db)
            .await?;
        if known == 0 {
            let why = t("api.tutoring_objective_not_found");
            return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
        }
    }
    // Without a pole, it stands for all of them.
    let pole_id = pole_sent(db, &member.guild_id, body.get("hierarchyId")).await?;
    let role_ids = body.get("grantRoleIds").and_then(Value::as_array);
    let role_ids: Option<Vec<String>> = role_ids.map(|sent| {
        let ids = sent.iter().filter_map(Value::as_str);
        ids.filter(|id| is_discord_id(id))
            .map(str::to_string)
            .collect()
    });
    check_roles(&member.guild_id, role_ids.as_deref().unwrap_or_default()).await?;

    let place = body.get("sortOrder").and_then(Value::as_f64);
    let mut row = ActiveModel {
        category: Set(category),
        title: Set(title),
        description: Set(non_empty_text(body.get("description"), LONGEST_DESCRIPTION)),
        sort_order: place.map_or(NotSet, |place| Set(place.floor() as i32)),
        hierarchy_id: Set(pole_id),
        grade: Set(non_empty_text(body.get("grade"), LONGEST_NAME)),
        ..Default::default()
    };
    if let Some(role_ids) = role_ids {
        row.grant_role_ids = Set(Some(role_ids));
    }
    if let Some(section) = body.get("grantDashboardSection") {
        row.grant_dashboard_section = Set(non_empty_text(Some(section), LONGEST_SECTION));
    }
    let (objective, action) = match changed_id {
        Some(id) => {
            row.id = Set(id.to_string());
            (row.update(db).await?, "Objectif de tutorat modifié")
        }
        None => {
            row.guild_id = Set(data_id);
            (row.insert(db).await?, "Objectif de tutorat ajouté")
        }
    };

    let details = format!("« {} » ({}).", objective.title, objective.category);
    note(db, &member, action, &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let made = ObjectiveAnswer {
        item: (&objective).into(),
    };
    Ok((StatusCode::CREATED, Json(made)).into_response())
}

/// `DELETE /tutoring/items/{item_id}`, with what tutorings noted about it.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ObjectiveInPath { item_id }): Path<ObjectiveInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Managing).await?;

    let Some(title) = search!(Entity => Id eq item_id.as_str(), GuildId eq data_id)
        .into_select()
        .select_only()
        .column(Column::Title)
        .into_tuple::<String>()
        .one(db)
        .await?
    else {
        let why = t("api.tutoring_objective_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    Entity::delete_by_id(item_id).exec(db).await?;

    let details = format!("« {title} ».");
    note(db, &member, "Objectif de tutorat supprimé", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
