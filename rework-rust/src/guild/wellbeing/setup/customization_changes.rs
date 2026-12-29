//! `PUT /wellbeing/customization`, its `/import` and `/board-columns`: what the
//! cell names itself, saved.
use runique::prelude::serde_json::{self, Value, json};
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use super::customization::{
    Customization, Labeled, categories, columns, crisis_steps, note_templates, tags, task_plans,
};
use crate::{Cell, cases::network_cases::servers_around, refused};
use base_database::db::now;
use base_discord::server_content::server;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::strings_in,
    sent_values::{cut_text, text},
};
use entities_support::{wellbeing_case as case, wellbeing_config as config};
use guild_core::access::Own;

const ACTION: &str = "Réglages Cellule de suivi";

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

/// What the cell sets, in the order of its page.
#[derive(Clone, Copy)]
enum Kind {
    Categories,
    CrisisTasks,
    TaskPlans,
    Tags,
    NoteTemplates,
}

impl Kind {
    const ALL: [Self; 5] = [
        Self::Categories,
        Self::CrisisTasks,
        Self::TaskPlans,
        Self::Tags,
        Self::NoteTemplates,
    ];

    /// The name the page gives it.
    fn name(self) -> &'static str {
        match self {
            Self::Categories => "categories",
            Self::CrisisTasks => "crisisTasks",
            Self::TaskPlans => "taskPlans",
            Self::Tags => "tags",
            Self::NoteTemplates => "noteTemplates",
        }
    }

    /// Its name in the journal, and what an empty list means there.
    fn in_journal(self) -> (&'static str, &'static str) {
        match self {
            Self::Categories => ("Catégories", "catégories de départ"),
            Self::CrisisTasks => ("Protocole de crise", "protocole de départ"),
            Self::TaskPlans => ("Plans d'action types", "aucun"),
            Self::Tags => ("Étiquettes", "aucune"),
            Self::NoteTemplates => ("Trames de notes", "aucune"),
        }
    }

    fn saved_in(self, config: &config::Model) -> &Value {
        match self {
            Self::Categories => &config.case_categories,
            Self::CrisisTasks => &config.crisis_tasks,
            Self::TaskPlans => &config.task_plans,
            Self::Tags => &config.case_tags,
            Self::NoteTemplates => &config.note_templates,
        }
    }

    /// The list without what the page would refuse.
    fn checked(self, list: &Value) -> Value {
        match self {
            Self::Categories => json!(categories(list)),
            Self::CrisisTasks => json!(crisis_steps(list)),
            Self::TaskPlans => json!(task_plans(list)),
            Self::Tags => json!(tags(list)),
            Self::NoteTemplates => json!(note_templates(list)),
        }
    }

    fn save_in(self, changes: &mut config::ActiveModel, list: Value) {
        match self {
            Self::Categories => changes.case_categories = Set(list),
            Self::CrisisTasks => changes.crisis_tasks = Set(list),
            Self::TaskPlans => changes.task_plans = Set(list),
            Self::Tags => changes.case_tags = Set(list),
            Self::NoteTemplates => changes.note_templates = Set(list),
        }
    }

    fn described(self, list: &Value) -> String {
        let (name, none) = self.in_journal();
        let labels = list.as_array().into_iter().flatten();
        let labels: Vec<&str> = labels.filter_map(|item| item["label"].as_str()).collect();
        if labels.is_empty() {
            format!("{name} : {none}")
        } else {
            format!("{name} : {}", labels.join(", "))
        }
    }
}

/// Saves the lists of `changes`, writes a line of the journal for each one, and
/// gives everything the cell set.
async fn save(
    engine: &AEngine,
    cell: &Cell,
    changes: Vec<(Kind, Value)>,
    origin: &str,
) -> Result<Response, Failure> {
    let lines: Vec<String> = changes
        .iter()
        .map(|(kind, list)| format!("{}{origin}", kind.described(list)))
        .collect();
    let mut row = config::ActiveModel {
        guild_id: Set(cell.guild_id().to_owned()),
        ..Default::default()
    };
    for (kind, list) in changes {
        kind.save_in(&mut row, list);
    }
    let saved = row.update(&engine.db).await?;
    for line in &lines {
        cell.noted(engine, "Manuel", ACTION, line).await;
    }
    let customization = Customization::of(Some(&saved));
    Ok(Json(CustomizationAnswer { customization }).into_response())
}

#[derive(Serialize)]
struct CustomizationAnswer<'a> {
    customization: Customization<'a>,
}

#[derive(Serialize)]
struct ColumnsAnswer<'a> {
    columns: Vec<Labeled<'a>>,
}

/// `PUT /wellbeing/customization`: only the lists it sends change.
pub async fn save_customization(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let cell = Cell::enter_as_team(&engine.db, member).await?;
    let changes: Vec<(Kind, Value)> = Kind::ALL
        .into_iter()
        .filter_map(|kind| Some((kind, kind.checked(sent.get(kind.name())?))))
        .collect();
    if changes.is_empty() {
        return Err(bad_request("api.wellbeing_no_setting_sent"));
    }
    save(&engine, &cell, changes, "").await
}

/// `POST /wellbeing/customization/import`: `{ guildId, kinds }`. The lists of
/// another cell of the network replace those of this one.
pub async fn import(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let source_id = cut_text(text(sent.get("guildId")), 20);
    let source = config::Entity::find_by_id(source_id)
        .filter(config::Column::GuildId.ne(cell.guild_id()))
        .filter(config::Column::GuildId.in_subquery(servers_around(cell.guild_id())))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.wellbeing_not_in_network"))?;
    if !source.enabled || !source.network_pool {
        return Err(refused(StatusCode::FORBIDDEN, "api.wellbeing_not_shared"));
    }
    let asked: Vec<&str> = strings_in(sent.get("kinds").unwrap_or(&Value::Null)).collect();
    let changes: Vec<(Kind, Value)> = Kind::ALL
        .into_iter()
        .filter(|kind| asked.contains(&kind.name()))
        .map(|kind| (kind, kind.checked(kind.saved_in(&source))))
        .collect();
    if changes.is_empty() {
        return Err(bad_request("api.wellbeing_no_setting_chosen"));
    }

    let server = server::server(source_id).await.ok();
    let name = server.as_deref().and_then(Option::as_ref);
    let name = name.map_or(source_id, |server| &server.name);
    save(&engine, &cell, changes, &format!(" (repris de {name})")).await
}

/// `PUT /wellbeing/board-columns`: `{ columns }`. The cases of a column taken
/// away go back under their status.
pub async fn write_columns(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let columns = columns(sent.get("columns").unwrap_or(&Value::Null));
    let saved = serde_json::to_value(&columns).unwrap_or_default();

    let transaction = db.begin().await?;
    let changes = config::ActiveModel {
        guild_id: Set(cell.guild_id().to_owned()),
        board_columns: Set(saved),
        ..Default::default()
    };
    changes.update(&transaction).await?;
    let kept = columns.iter().map(|column| column.id.as_ref());
    case::Entity::update_many()
        .set(case::ActiveModel {
            stage: Set(None),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(case::Column::GuildId.eq(cell.guild_id()))
        .filter(case::Column::Stage.is_not_null())
        .filter(case::Column::Stage.is_not_in(kept))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    let labels: Vec<&str> = columns.iter().map(|column| column.label).collect();
    let details = match labels.as_slice() {
        [] => "Colonnes du suivi : aucune".to_owned(),
        labels => format!("Colonnes du suivi : {}", labels.join(", ")),
    };
    let action = "Colonnes Cellule de suivi";
    cell.noted(&engine, "Manuel", action, &details).await;
    Ok(Json(ColumnsAnswer { columns }).into_response())
}
