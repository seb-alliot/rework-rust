//! The templates of the gallery, reported or hidden.
use runique::prelude::Serialize;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};
use sea_orm::Condition;

use super::refused;
use crate::{Decision, enter, log};
use base::{
    auth::signed_in::SignedIn,
    common::{
        web::{request::JsonBody, response::Failure},
        writing::format::iso_date,
    },
};
use entities_websites::site_template as template;

const MOST_TEMPLATES: u64 = 100;

#[derive(Serialize)]
pub struct TemplatesAnswer<'a> {
    pub templates: Vec<ListedTemplate<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedTemplate<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub author_guild_id: &'a str,
    pub hidden: bool,
    pub reporter_ids: &'a [String],
    pub uses: i32,
    pub created_at: String,
}

/// `GET /api/admin/sites/templates`: the templates hidden from the gallery
/// and those someone reported, the latest changed first.
pub async fn read_reported_templates(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &session).await?;
    let nobody: Vec<String> = Vec::new();
    let hidden_or_reported = Condition::any()
        .add(template::Column::Hidden.eq(true))
        .add(template::Column::ReporterIds.ne(nobody));
    let templates = template::Entity::find()
        .filter(hidden_or_reported)
        .order_by_desc(template::Column::UpdatedAt)
        .limit(MOST_TEMPLATES)
        .all(db)
        .await?;
    let templates: Vec<_> = templates
        .iter()
        .map(|template| ListedTemplate {
            id: &template.id,
            name: &template.name,
            author_guild_id: &template.author_guild_id,
            hidden: template.hidden,
            reporter_ids: template.reporter_ids.as_deref().unwrap_or_default(),
            uses: template.uses,
            created_at: iso_date(&template.created_at),
        })
        .collect();
    Ok(Json(TemplatesAnswer { templates }).into_response())
}

#[derive(Deserialize)]
pub struct TemplateInPath {
    template_id: String,
}

/// `POST /api/admin/sites/templates/{template_id}/hidden`: hides a template
/// from the gallery, or puts it back. Back in the gallery, its reports are
/// cleared: they were answered.
pub async fn hide_template(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(TemplateInPath { template_id }): Path<TemplateInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &session).await?;
    let hidden = body.get("hidden").and_then(Value::as_bool) == Some(true);
    let is_known = template::Entity::find_by_id(template_id.as_str())
        .count(db)
        .await?
        > 0;
    if !is_known {
        return Err(refused(StatusCode::NOT_FOUND, "template_missing"));
    }

    let mut changes = template::ActiveModel {
        id: Set(template_id.clone()),
        hidden: Set(hidden),
        ..Default::default()
    };
    if !hidden {
        changes.reporter_ids = Set(Some(Vec::new()));
    }
    changes.update(db).await?;

    let (action, summary) = if hidden {
        ("site.template_hide", "Modèle de site masqué de la galerie")
    } else {
        (
            "site.template_show",
            "Modèle de site rétabli dans la galerie",
        )
    };
    let decision = Decision {
        action,
        target_type: Some("site_template"),
        target_id: Some(&template_id),
        summary: summary.to_string(),
        metadata: Some(json!({ "templateId": template_id })),
    };
    log(db.clone(), &session, decision);
    Ok(Json(json!({ "ok": true })).into_response())
}
