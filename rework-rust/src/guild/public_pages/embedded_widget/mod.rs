//! `GET /api/public/widgets/{guild_id}/embed`: the figures, the messages or the
//! first members of a server, as a small page any website may show in a frame:
//! `?type=stats|messages|leaderboard&theme=dark|light&accent=#818cf8&days=7`.
mod contents;
mod look;

use runique::{prelude::*, translation::Lang};

use base_discord::server_content::server::{self, Server};
use base_discord_people::identities::still_icon_of;
use base_web::{
    request::{GuildInPath, text_asked},
    response::Failure,
};
use base_writing::{format::is_hex_color, html::escaped};
use entities_servers::guild;
use guild_core::language;
use look::Look;

const ICON_SIZE: u16 = 64;
const USUAL_ACCENT: &str = "#818cf8";

/// What this page brings instead of the dashboard's own policy: any site may
/// frame it.
const HEADERS: [(&str, &str); 3] = [
    ("content-type", "text/html; charset=UTF-8"),
    ("content-security-policy", "frame-ancestors *"),
    ("cache-control", "public, max-age=60"),
];

/// The server the widget is about.
struct Shown<'a> {
    guild_id: &'a str,
    server: Option<&'a Server>,
    /// The language of the server, not the visitor's: the widget is on its site.
    lang: Lang,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
    Query(asked): Query<HashMap<String, String>>,
) -> Result<Response, Failure> {
    let Some(guild_id) = guild_id else {
        let why = "Identifiant de serveur invalide";
        return Ok((StatusCode::BAD_REQUEST, why).into_response());
    };
    let db = &engine.db;
    let is_known = search!(guild::Entity => Id eq guild_id.as_str())
        .count(db)
        .await?
        > 0;
    // Discord out of reach only costs the name and the icon.
    let server = server::server(&guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    if !is_known && server.is_none() {
        return Ok((StatusCode::NOT_FOUND, "Serveur introuvable").into_response());
    }

    let shown = Shown {
        guild_id: &guild_id,
        server,
        lang: language::spoken_on(db, &guild_id).await,
    };
    let body = match text_asked(&asked, "type") {
        Some("messages") => {
            let days = match text_asked(&asked, "days") {
                Some("14") => 14,
                Some("30") => 30,
                _ => 7,
            };
            contents::messages(db, &shown, days).await?
        }
        Some("leaderboard") => contents::leaderboard(db, &shown).await?,
        _ => contents::figures(db, &shown).await?,
    };
    let look = Look::of(
        text_asked(&asked, "theme") == Some("light"),
        text_asked(&asked, "accent")
            .filter(|accent| is_hex_color(accent))
            .unwrap_or(USUAL_ACCENT),
    );
    Ok((HEADERS, shown.page(&look, &body)).into_response())
}

impl Shown<'_> {
    fn page(&self, look: &Look, body: &str) -> String {
        let unnamed = self.lang.get("bot.x2_ih_verif_server_fallback");
        let name = self.server.map_or(&*unnamed, |server| &server.name);
        let name = escaped(name);
        let icon = self
            .server
            .and_then(|server| still_icon_of(server, ICON_SIZE, "png"))
            .map(|url| format!("<img class=\"icon\" src=\"{}\" alt=\"\" />", escaped(&url)))
            .unwrap_or_default();
        format!(
            "<!doctype html>
<html lang=\"{}\">
<head>
<meta charset=\"utf-8\" />
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\" />
<title>{name} — Widget Kotbo</title>
<style>{}</style>
</head>
<body>
  <div class=\"widget\">
    <div class=\"head\">
      {icon}
      <div class=\"title\">{name}</div>
      <span class=\"badge\">Kotbo</span>
    </div>
    {body}
  </div>
</body>
</html>",
            self.lang.code(),
            look.style(),
        )
    }
}
