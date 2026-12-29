//! What a server does of the templates once they are there: going back to its site before
//! the last one applied, or keeping it; reporting one, or removing its own.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{ActiveValue::Unchanged, TransactionTrait},
};

use crate::{SiteMember, forbidden, public_copy, refused};
use base_web::response::Failure;
use entities_websites::{community_site as site, site_page as page, site_template as template};

const HIDDEN_AFTER_REPORTS: usize = 5;
/// Where the settings of a site keep what it was before its last template.
const BEFORE: &str = "templateUndo";
const APPLIED: &str = "templateId";

#[derive(Deserialize)]
pub struct TemplateInPath {
    template_id: String,
}

/// The site as the last template applied found it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Before {
    theme: String,
    #[serde(default)]
    theme_settings: Option<Value>,
    #[serde(default)]
    navigation: Option<Value>,
    #[serde(default)]
    home_page_id: Option<String>,
    #[serde(default)]
    created_page_ids: Vec<String>,
}

/// The site the member manages.
fn managed(member: &SiteMember) -> Result<&site::Model, Failure> {
    if !member.manage {
        return Err(forbidden());
    }
    let missing = || refused(StatusCode::NOT_FOUND, "site_missing");
    member.site.as_ref().ok_or_else(missing)
}

/// The settings of the site without `names`.
fn settings_without(site: &site::Model, names: &[&str]) -> Value {
    let mut settings = site.settings.as_object().cloned().unwrap_or_default();
    settings.retain(|name, _| !names.contains(&name.as_str()));
    Value::Object(settings)
}

/// `POST /templates/undo`: the look, the menu and the home page are those of before, and
/// the pages the template made are gone.
pub async fn undo(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
) -> Result<Response, Failure> {
    let site = managed(&member)?;
    let before = Before::deserialize(&site.settings[BEFORE]);
    let before = before.map_err(|_| refused(StatusCode::CONFLICT, "nothing_to_undo"))?;

    let transaction = engine.db.begin().await?;
    let restored = site::ActiveModel {
        id: Unchanged(site.id.clone()),
        theme: Set(before.theme),
        theme_settings: Set(before.theme_settings.unwrap_or_else(|| json!({}))),
        navigation: Set(before.navigation.unwrap_or_else(|| json!([]))),
        home_page_id: Set(before.home_page_id),
        settings: Set(settings_without(site, &[BEFORE, APPLIED])),
        ..Default::default()
    };
    restored.update(&transaction).await?;
    page::Entity::delete_many()
        .filter(page::Column::SiteId.eq(site.id.as_str()))
        .filter(page::Column::Id.is_in(before.created_page_ids))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    public_copy::forget_with_address(&engine, &member.guild_id, &site.slug).await;
    Ok(done())
}

/// `POST /templates/keep`: the last template applied can't be undone any more.
pub async fn keep(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
) -> Result<Response, Failure> {
    let site = managed(&member)?;
    let kept = site::ActiveModel {
        id: Unchanged(site.id.clone()),
        settings: Set(settings_without(site, &[BEFORE])),
        ..Default::default()
    };
    kept.update(&engine.db).await?;
    Ok(done())
}

/// `POST /templates/{template_id}/report`: once for each member. Reported too often, it is
/// hidden from the other servers.
pub async fn report(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(TemplateInPath { template_id }): Path<TemplateInPath>,
) -> Result<Response, Failure> {
    let transaction = engine.db.begin().await?;
    // Held until it is written: two reports at once would count for one.
    let reporters: Option<Option<Vec<String>>> =
        search!(template::Entity => Id eq template_id.as_str())
            .into_select()
            .select_only()
            .column(template::Column::ReporterIds)
            .lock_exclusive()
            .into_tuple()
            .one(&transaction)
            .await?;
    let mut reporters = reporters.ok_or_else(template_missing)?.unwrap_or_default();
    if !reporters.contains(&member.user_id) {
        reporters.push(member.user_id);
        let is_hidden = reporters.len() >= HIDDEN_AFTER_REPORTS;
        let reported = template::ActiveModel {
            id: Unchanged(template_id),
            reporter_ids: Set(Some(reporters)),
            hidden: if is_hidden { Set(true) } else { NotSet },
            ..Default::default()
        };
        reported.update(&transaction).await?;
    }
    transaction.commit().await?;
    Ok(done())
}

/// `DELETE /templates/{template_id}`: one this server shared.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(TemplateInPath { template_id }): Path<TemplateInPath>,
) -> Result<Response, Failure> {
    if !member.manage {
        return Err(forbidden());
    }
    let removed = template::Entity::delete_many()
        .filter(template::Column::Id.eq(template_id))
        .filter(template::Column::AuthorGuildId.eq(member.guild_id))
        .exec(&engine.db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(template_missing());
    }
    Ok(done())
}

fn template_missing() -> Failure {
    refused(StatusCode::NOT_FOUND, "template_missing")
}

fn done() -> Response {
    Json(json!({ "ok": true })).into_response()
}
