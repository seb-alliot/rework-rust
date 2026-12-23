//! `/api/admin/whitelabel`: the bots Kotbo runs under another name. Starting
//! or stopping one, and giving it a server, stay with the bot: its processes
//! keep that in memory.
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::ActiveValue;

use super::{Admin, Decision, server_names};
use crate::{
    common::{
        format::{iso_date, merged},
        request::JsonBody,
        response::Failure,
        sent_values::{is_truthy, number},
        whole_row::whole_row,
    },
    entities::{
        custom_bot_config as custom, guild,
        white_label_instance::{ActiveModel, Column, Entity, Model},
    },
    settings::origin_of,
};

const TARGET: &str = "whitelabel";
/// What the name of a server's own bot starts with, before the server.
const OF_SERVER: &str = "cb-";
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

#[derive(Deserialize)]
pub struct InstanceInPath {
    instance_id: String,
}

fn bad(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

async fn found(db: &ADb, id: &str) -> Result<Model, Failure> {
    let instance = Entity::find_by_id(id).one(db).await?;
    instance.ok_or_else(|| {
        let why = t("api.whitelabel_not_found");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })
}

/// What a page needs to name an instance.
fn named(instance: &Model) -> Value {
    json!({
        "instance": { "id": instance.id, "slug": instance.slug, "name": instance.name },
    })
}

/// `GET /api/admin/whitelabel`: the latest first, without their secrets. A
/// server's own bot comes with its server and its state.
pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let db = &engine.db;
    let instances = Entity::find()
        .order_by_desc(Column::CreatedAt)
        .all(db)
        .await?;
    let servers: HashSet<&str> = instances
        .iter()
        .filter_map(|instance| instance.slug.strip_prefix(OF_SERVER))
        .collect();
    let counts = guild::Entity::find()
        .select_only()
        .column(guild::Column::InstanceId)
        .column_as(guild::Column::Id.count(), "servers")
        .filter(guild::Column::InstanceId.is_not_null())
        .group_by(guild::Column::InstanceId)
        .into_tuple::<(String, i64)>()
        .all(db);
    let plans = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::Id,
            guild::Column::Plan,
            guild::Column::InstanceId,
        ])
        .filter(guild::Column::Id.is_in(servers.iter().copied()))
        .into_tuple::<(String, String, Option<String>)>()
        .all(db);
    type State = (
        String,
        bool,
        Option<String>,
        Option<String>,
        Option<NaiveDateTime>,
    );
    let states = custom::Entity::find()
        .select_only()
        .columns([
            custom::Column::GuildId,
            custom::Column::IsRunning,
            custom::Column::LastError,
            custom::Column::CustomDashboardUrl,
            custom::Column::CustomDomainVerifiedAt,
        ])
        .filter(custom::Column::GuildId.is_in(servers.iter().copied()))
        .into_tuple::<State>()
        .all(db);
    let (counts, plans, states, names) =
        tokio::try_join!(counts, plans, states, server_names::of(db, &servers))?;
    let counts: HashMap<String, i64> = counts.into_iter().collect();

    let instances: Vec<Value> = instances
        .iter()
        .map(|instance| {
            let server = instance.slug.strip_prefix(OF_SERVER);
            let of_server = server.map(|id| {
                let plan = plans.iter().find(|(known, _, _)| known == id);
                let state = states.iter().find(|(known, ..)| known == id);
                let is_served = plan.is_some_and(|(_, _, by)| by.as_ref() == Some(&instance.id));
                json!({
                    "guildId": id,
                    "guildName": names.get(id),
                    "plan": plan.map(|(_, plan, _)| plan),
                    "isRunning": state.is_some_and(|(_, is_running, ..)| *is_running),
                    "lastError": state.and_then(|(_, _, error, ..)| error.as_ref()),
                    "domain": state
                        .filter(|(.., verified_at)| verified_at.is_some())
                        .and_then(|(_, _, _, domain, _)| domain.as_ref()),
                    // The server is served by this bot: Kotbo left it.
                    "switched": is_served,
                })
            });
            json!({
                "id": instance.id,
                "slug": instance.slug,
                "name": instance.name,
                "enabled": instance.enabled,
                "discordClientId": instance.discord_client_id,
                "dashboardUrl": instance.dashboard_url,
                "apiPort": instance.api_port,
                "brandName": instance.brand_name,
                "brandColor": instance.brand_color,
                "brandLogoUrl": instance.brand_logo_url,
                "brandFaviconUrl": instance.brand_favicon_url,
                "brandFooterText": instance.brand_footer_text,
                "ownerId": instance.owner_id,
                "maxGuilds": instance.max_guilds,
                "guildCount": counts.get(&instance.id).copied().unwrap_or(0),
                "createdAt": iso_date(&instance.created_at),
                "updatedAt": iso_date(&instance.updated_at),
                "kind": if server.is_some() { "custom-bot" } else { "whitelabel" },
                "customBot": of_server,
            })
        })
        .collect();
    Ok(Json(json!({ "instances": instances })).into_response())
}

/// The end of a secret, enough to recognise it.
fn masked(secret: &str, shown: usize) -> String {
    let start = secret.char_indices().rev().nth(shown.saturating_sub(1));
    format!("••••{}", &secret[start.map_or(0, |(at, _)| at)..])
}

/// `GET /api/admin/whitelabel/{instance_id}`: with its servers, its secrets
/// masked.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Path(InstanceInPath { instance_id }): Path<InstanceInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let instance = found(db, &instance_id).await?;
    let servers: Vec<(String, bool)> = guild::Entity::find()
        .select_only()
        .columns([guild::Column::Id, guild::Column::Activated])
        .filter(guild::Column::InstanceId.eq(instance_id))
        .into_tuple()
        .all(db)
        .await?;
    let servers: Vec<Value> = servers
        .into_iter()
        .map(|(id, is_activated)| json!({ "id": id, "activated": is_activated }))
        .collect();
    let has_secret = instance
        .jwt_secret
        .as_ref()
        .is_some_and(|secret| !secret.is_empty());
    let hidden = json!({
        "guilds": servers,
        "discordToken": masked(&instance.discord_token, 6),
        "discordClientSecret": masked(&instance.discord_client_secret, 4),
        "jwtSecret": has_secret.then_some("••••"),
    });
    let shown = merged([whole_row(&instance), hidden]);
    Ok(Json(json!({ "instance": shown })).into_response())
}

/// A whole number the database can hold.
fn whole(sent: &Value) -> Result<i32, Failure> {
    let limits = f64::from(i32::MIN)..=f64::from(i32::MAX);
    number(Some(sent))
        .filter(|number| number.fract() == 0.0 && limits.contains(number))
        .map(|number| number as i32)
        .ok_or_else(|| bad("api.payload_invalid"))
}

/// `POST /api/admin/whitelabel`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    if body.is_null() {
        return Err(bad("api.json_body_required"));
    }
    let sent = |name: &str| {
        let sent = body.get(name).and_then(Value::as_str);
        sent.filter(|text| !text.is_empty()).map(str::to_string)
    };
    let needed = |name: &str| sent(name).ok_or_else(|| bad("api.whitelabel_missing_fields"));
    let size = |name: &str| {
        let sent = body.get(name).filter(|sent| is_truthy(sent));
        sent.map(whole).transpose()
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
            Some(_) => Err(bad("api.payload_invalid")),
        }
    }

    /// A text `null` takes away.
    fn optional(&self, name: &str) -> Result<ActiveValue<Option<String>>, Failure> {
        match self.0.get(name) {
            None => Ok(NotSet),
            Some(Value::Null) => Ok(Set(None)),
            Some(Value::String(text)) => Ok(Set(Some(text.clone()))),
            Some(_) => Err(bad("api.payload_invalid")),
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
            Some(port) => Set(Some(whole(port)?)),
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
            Some(Value::Null) => return Err(bad("api.payload_invalid")),
            Some(most) => Set(whole(most)?),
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
        return Err(bad("api.json_body_required"));
    }
    let before = found(db, &instance_id).await?;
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
        id: ActiveValue::Unchanged(before.id),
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
    let removed = found(db, &instance_id).await?;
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
        summary: format!("Instance marque blanche supprimée : {}", removed.slug),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
