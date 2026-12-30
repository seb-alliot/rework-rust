//! `/api/dashboard/guilds/{guild_id}/absences/ical-link`: the address a member
//! of the staff gives their calendar to follow their planning, which `ical_feed`
//! answers.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use runique::prelude::serde_json::json;
use runique::{
    hmac::{Hmac, KeyInit, Mac},
    prelude::*,
    translation::t,
};

use super::{Doing, enter, told};
use base_database::db::now;
use base_settings::SETTINGS;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_team::staff_member::{Column, Entity};
use guild_core::{access::Own, network::data_server_of};

/// What the signature is for: a token signed for something else isn't a link.
const PURPOSE: &str = "planning-ical:v1";

/// The characters kept of the signature.
const SIGNATURE_LENGTH: usize = 32;

/// `GET /absences/ical-link`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let version = version(db, &member.guild_id, &member.session.user_id).await?;
    Ok(link(&member.guild_id, &member.session.user_id, version))
}

/// `POST /absences/ical-link/regenerate`: the links given so far stop working.
pub async fn renew(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let (guild_id, user_id) = (member.guild_id.as_str(), member.session.user_id.as_str());
    let data_id = data_server_of(db, guild_id, Entity).await;
    // The database adds one: two requests at once give two versions.
    let next_version = {
        // Here only: its methods would hide those of columns.
        use sea_query::ExprTrait;
        Expr::col(Column::IcalTokenVersion).add(1)
    };
    let renewed = Entity::update_many()
        .col_expr(Column::IcalTokenVersion, next_version)
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id))
        .exec_with_returning(db)
        .await?;
    let line = renewed.first().ok_or_else(not_in_staff)?;
    let version = line.ical_token_version;
    told(&engine, guild_id).await;
    Ok(link(guild_id, user_id, version))
}

/// The version of the member's links; refuses someone who isn't in the staff.
async fn version(db: &ADb, guild_id: &str, user_id: &str) -> Result<i32, Failure> {
    let data_id = data_server_of(db, guild_id, Entity).await;
    let version: Option<i32> = search!(Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .column(Column::IcalTokenVersion)
        .into_tuple()
        .one(db)
        .await?;
    version.ok_or_else(not_in_staff)
}

fn not_in_staff() -> Failure {
    Failure::refused(StatusCode::FORBIDDEN, &t("api.absence_not_in_staff"))
}

fn link(guild_id: &str, user_id: &str, version: i32) -> Response {
    let token = token(guild_id, user_id, version, &SETTINGS.jwt_secret);
    Json(json!({ "path": format!("/api/public/planning/{token}.ics") })).into_response()
}

/// The server, the member and the version of their links, then a signature
/// only Kotbo can write. A link from before the versions has none: it is
/// version 0.
fn token(guild_id: &str, user_id: &str, version: i32, secret: &str) -> String {
    let named = if version > 0 {
        format!("{guild_id}.{user_id}.{version}")
    } else {
        format!("{guild_id}.{user_id}")
    };
    let named = URL_SAFE_NO_PAD.encode(named);
    let signature = URL_SAFE_NO_PAD.encode(signed(&named, secret).finalize().into_bytes());
    format!("{named}.{}", &signature[..SIGNATURE_LENGTH])
}

fn signed(named: &str, secret: &str) -> Hmac<Sha256> {
    let mut signed =
        Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC takes a key of any length");
    signed.update(format!("{PURPOSE}:{named}").as_bytes());
    signed
}

/// Whose planning a link opens, and which of their links it is.
pub(super) struct Named {
    pub guild_id: String,
    pub user_id: String,
    pub version: i32,
}

/// Who `token` names; `None` when Kotbo didn't sign it.
pub(super) fn named_by(token: &str, secret: &str) -> Option<Named> {
    let (named, signature) = token.split_once('.')?;
    if signature.len() != SIGNATURE_LENGTH {
        return None;
    }
    let signature = URL_SAFE_NO_PAD.decode(signature).ok()?;
    // Compared in constant time.
    signed(named, secret)
        .verify_truncated_left(&signature)
        .ok()?;
    let named = String::from_utf8(URL_SAFE_NO_PAD.decode(named).ok()?).ok()?;
    let mut parts = named.split('.');
    let (guild_id, user_id) = (parts.next()?, parts.next()?);
    let version = parts
        .next()
        .map_or(Some(0), |version| version.parse().ok())?;
    let is_known = is_discord_id(guild_id) && is_discord_id(user_id) && version >= 0;
    is_known.then(|| Named {
        guild_id: guild_id.to_string(),
        user_id: user_id.to_string(),
        version,
    })
}
