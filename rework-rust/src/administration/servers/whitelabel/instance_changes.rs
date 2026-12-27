//! Adding a bot, changing it and removing it.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::ActiveValue;

use super::{InstanceInPath, TARGET, bad_request, named, not_found};
use base_database::db::read_column;
use base_settings::origin_of;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{is_truthy, number};
use bot_administrators::{Admin, Decision};
use entities_servers::{
    guild,
    white_label_instance::{ActiveModel, Column, Entity},
};

const USUAL_COLOUR: &str = "#5865F2";

/// What an instance can change, in the order the journal names it.
const FIELDS: [&str; 17] = [
    "name",
    "slug",
    "enabled",
    "discordToken",
    "discordClientId",
    "discordClientSecret",
    "discordRedirectUri",
    "dashboardUrl",
    "apiPort",
    "brandName",
    "brandColor",
    "brandLogoUrl",
    "brandFaviconUrl",
    "brandFooterText",
    "jwtSecret",
    "ownerId",
    "maxGuilds",
];

/// A whole number the database can hold.
fn whole_number(sent: &Value) -> Result<i32, Failure> {
    let limits = f64::from(i32::MIN)..=f64::from(i32::MAX);
    number(Some(sent))
        .filter(|number| number.fract() == 0.0 && limits.contains(number))
        .map(|number| number as i32)
        .ok_or_else(|| bad_request("api.payload_invalid"))
}

/// The slug of an instance that exists; its secrets stay in the database.
async fn slug_of(db: &ADb, id: &str) -> Result<String, Failure> {
    let slug = read_column::<Entity, String>(db, Column::Slug, (Column::Id, id)).await?;
    slug.ok_or_else(not_found)
}

/// `POST /api/admin/whitelabel`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    if body.is_null() {
        return Err(bad_request("api.json_body_required"));
    }
    let sent = |name: &str| {
        let sent = body.get(name).and_then(Value::as_str);
        sent.filter(|text| !text.is_empty()).map(str::to_string)
    };
    let needed =
        |name: &str| sent(name).ok_or_else(|| bad_request("api.whitelabel_missing_fields"));
    let size = |name: &str| {
        let sent = body.get(name).filter(|sent| is_truthy(sent));
        sent.map(whole_number).transpose()
    };
    let slug = needed("slug")?;
    let instance = ActiveModel {
        slug: Set(slug.clone()),
        name: Set(needed("name")?),
        discord_token: Set(needed("discordToken")?),
        discord_client_id: Set(needed("discordClientId")?),
        discord_client_secret: Set(needed("discordClientSecret")?),
        owner_id: Set(needed("ownerId")?),
        discord_redirect_uri: Set(sent("discordRedirectUri")),
        dashboard_url: Set(sent("dashboardUrl")),
        api_port: Set(size("apiPort")?),
        brand_name: Set(sent("brandName")),
        brand_color: Set(sent("brandColor").unwrap_or_else(|| USUAL_COLOUR.to_string())),
        brand_logo_url: Set(sent("brandLogoUrl")),
        brand_favicon_url: Set(sent("brandFaviconUrl")),
        brand_footer_text: Set(sent("brandFooterText")),
        max_guilds: Set(size("maxGuilds")?.unwrap_or(1)),
        ..Default::default()
    };
    let taken = Entity::find()
        .filter(Column::Slug.eq(slug.as_str()))
        .count(db)
        .await?;
    if taken > 0 {
        let why = tf("api.whitelabel_slug_taken", &[&slug]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let added = instance.insert(db).await?;
    let decision = Decision {
        action: "whitelabel.create",
        target_type: Some(TARGET),
        target_id: Some(&added.id),
        summary: format!(
            "Instance marque blanche créée : {} ({})",
            added.name, added.slug
        ),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok((StatusCode::CREATED, Json(named(&added))).into_response())
}

/// What a page sends to change, read field by field.
struct Sent<'a>(&'a Value);

impl Sent<'_> {
    /// A text that can't be taken away.
    fn text(&self, name: &str) -> Result<ActiveValue<String>, Failure> {
        match self.0.get(name) {
            None => Ok(NotSet),
            Some(Value::String(text)) => Ok(Set(text.clone())),
            Some(_) => Err(bad_request("api.payload_invalid")),
        }
    }

    /// A text `null` takes away.
    fn optional(&self, name: &str) -> Result<ActiveValue<Option<String>>, Failure> {
        match self.0.get(name) {
            None => Ok(NotSet),
            Some(Value::Null) => Ok(Set(None)),
            Some(Value::String(text)) => Ok(Set(Some(text.clone()))),
            Some(_) => Err(bad_request("api.payload_invalid")),
        }
    }
}

fn changes_in(body: &Value) -> Result<ActiveModel, Failure> {
    let sent = Sent(body);
    let dashboard = body.get("dashboardUrl").and_then(Value::as_str);
    let dashboard = dashboard.filter(|address| !address.is_empty());
    Ok(ActiveModel {
        name: sent.text("name")?,
        slug: sent.text("slug")?,
        enabled: body
            .get("enabled")
            .map_or(NotSet, |sent| Set(is_truthy(sent))),
        discord_token: sent.text("discordToken")?,
        discord_client_id: sent.text("discordClientId")?,
        discord_client_secret: sent.text("discordClientSecret")?,
        discord_redirect_uri: sent.optional("discordRedirectUri")?,
        dashboard_url: sent.optional("dashboardUrl")?,
        dashboard_origin: dashboard.map_or(NotSet, |address| Set(Some(origin_of(address)))),
        api_port: match body.get("apiPort") {
            None => NotSet,
            Some(Value::Null) => Set(None),
            Some(port) => Set(Some(whole_number(port)?)),
        },
        brand_name: sent.optional("brandName")?,
        brand_color: sent.text("brandColor")?,
        brand_logo_url: sent.optional("brandLogoUrl")?,
        brand_favicon_url: sent.optional("brandFaviconUrl")?,
        brand_footer_text: sent.optional("brandFooterText")?,
        jwt_secret: sent.optional("jwtSecret")?,
        owner_id: sent.text("ownerId")?,
        max_guilds: match body.get("maxGuilds") {
            None => NotSet,
            Some(Value::Null) => return Err(bad_request("api.payload_invalid")),
            Some(most) => Set(whole_number(most)?),
        },
        ..Default::default()
    })
}

/// `PATCH /api/admin/whitelabel/{instance_id}`: only what is sent changes.
pub async fn edit(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(InstanceInPath { instance_id }): Path<InstanceInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    if body.is_null() {
        return Err(bad_request("api.json_body_required"));
    }
    slug_of(db, &instance_id).await?;
    let changes = changes_in(&body)?;
    if let Some(slug) = body.get("slug").and_then(Value::as_str) {
        let taken = Entity::find()
            .filter(Column::Slug.eq(slug))
            .filter(Column::Id.ne(instance_id.as_str()))
            .count(db)
            .await?;
        if taken > 0 {
            let why = json!({ "error": t("api.already_exists"), "code": "duplicate" });
            return Err(Failure::Refused(StatusCode::CONFLICT, why));
        }
    }

    let after = ActiveModel {
        id: ActiveValue::Unchanged(instance_id),
        ..changes
    }
    .update(db)
    .await?;

    // The names of the fields alone: secrets are among them.
    let fields: Vec<&str> = FIELDS
        .into_iter()
        .filter(|field| body.get(field).is_some())
        .collect();
    let decision = Decision {
        action: "whitelabel.update",
        target_type: Some(TARGET),
        target_id: Some(&after.id),
        summary: format!(
            "Instance marque blanche modifiée : {} ({})",
            after.slug,
            fields.join(", ")
        ),
        metadata: Some(json!({ "fields": fields })),
    };
    admin.log(db, decision).await;
    Ok(Json(named(&after)).into_response())
}

/// `DELETE /api/admin/whitelabel/{instance_id}`: once it serves no server.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(InstanceInPath { instance_id }): Path<InstanceInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let slug = slug_of(db, &instance_id).await?;
    let servers = guild::Entity::find()
        .filter(guild::Column::InstanceId.eq(instance_id.as_str()))
        .count(db)
        .await?;
    if servers > 0 {
        let why = tf("api.whitelabel_has_servers", &[&servers.to_string()]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    Entity::delete_by_id(instance_id.as_str()).exec(db).await?;
    let decision = Decision {
        action: "whitelabel.delete",
        target_type: Some(TARGET),
        target_id: Some(&instance_id),
        summary: format!("Instance marque blanche supprimée : {slug}"),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
