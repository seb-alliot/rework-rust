//! `GET /api/public/guilds/{guild_id}/leveling`: the levels of every member and
//! the curve they climb, for the public page of the ranking and nothing else.
use std::borrow::Cow;

use runique::{axum::http::HeaderMap, prelude::*, translation::tf};

use base_discord_people::present_members::{Known, known_members};
use base_web::{
    limits::rate_limiter,
    request::{GuildInPath, VisitorIp},
    response::Failure,
};
use entities_progression::{level_config as config, member_level as level};
use guild_core::{
    network::data_server_of,
    public_page::{ShownServer, USUAL_SERVER_NAME, admit, admit_a_page, known_id, shown_server},
};
use guild_progression::levels::Curve;

/// The page reads the ranking once: this only stops a loop.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(30, 60));

/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownMember<'a> {
    user_id: &'a str,
    xp: i32,
    level: i32,
    username: Option<&'a str>,
    display_name: Cow<'a, str>,
    avatar_url: Option<&'a str>,
}

/// The curve goes with the ranking: the page works out from it how far each
/// member is.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownCurve {
    base_xp: f64,
    linear_xp: f64,
    exponent: f64,
    max_level: i64,
}

#[derive(Serialize)]
struct PublicLevels<'a> {
    enabled: bool,
    #[serde(flatten)]
    server: ShownServer,
    curve: ShownCurve,
    levels: Vec<ShownMember<'a>>,
}

/// What a server without levels answers.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClosedLevels {
    enabled: bool,
    levels: [(); 0],
    guild_name: &'static str,
}

fn curve_of(settings: &config::Model) -> ShownCurve {
    let curve = Curve::normalised(
        Some(f64::from(settings.curve_base_xp)),
        Some(f64::from(settings.curve_linear_xp)),
        Some(settings.curve_exponent),
        Some(f64::from(settings.max_level)),
    );
    ShownCurve {
        base_xp: curve.base_xp,
        linear_xp: curve.linear_xp,
        exponent: curve.exponent,
        max_level: curve.max_level,
    }
}

fn shown<'a>(
    (user_id, xp, level): &'a (String, i32, i32),
    known: &'a HashMap<String, Known>,
) -> ShownMember<'a> {
    let who = known.get(user_id);
    let name = who.and_then(Known::shown_name);
    let picture = who.and_then(Known::picture);
    ShownMember {
        user_id,
        xp: *xp,
        level: *level,
        username: who.and_then(Known::account_name),
        display_name: name.map_or_else(|| tf("api.unnamed_user", &[user_id]).into(), Cow::Borrowed),
        avatar_url: picture.filter(|url| !url.is_empty()),
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    headers: HeaderMap,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let guild_id = known_id(guild_id)?;
    admit_a_page(&headers)?;
    admit(&READS, &visitor, "api.too_many_requests_retry_minute")?;
    let db = &engine.db;
    // The settings belong to the server itself, the levels to its network.
    let settings = search!(config::Entity => GuildId eq guild_id.as_str())
        .first(db)
        .await?
        .filter(|settings| settings.enabled);
    let Some(settings) = settings else {
        let closed = ClosedLevels {
            enabled: false,
            levels: [],
            guild_name: USUAL_SERVER_NAME,
        };
        return Ok(Json(closed).into_response());
    };

    let data_id = data_server_of(db, &guild_id, level::Entity).await;
    let members = search!(level::Entity => GuildId eq data_id, desc Xp)
        .into_select()
        .select_only()
        .columns([
            level::Column::UserId,
            level::Column::Xp,
            level::Column::Level,
        ])
        .into_tuple::<(String, i32, i32)>()
        .all(db)
        .await?;
    let user_ids: Vec<&str> = members.iter().map(|(id, ..)| id.as_str()).collect();
    let (server, known) = tokio::join!(
        shown_server(&guild_id),
        known_members(db, &guild_id, &user_ids, PICTURE),
    );
    let known = known?;
    Ok(Json(PublicLevels {
        enabled: true,
        server,
        curve: curve_of(&settings),
        levels: members.iter().map(|member| shown(member, &known)).collect(),
    })
    .into_response())
}
