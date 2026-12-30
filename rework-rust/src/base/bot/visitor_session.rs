//! Who the visitor is, told to the bot. Runique's session holds the key of what
//! Redis keeps of the member; the bot reads that key in a cookie, which the
//! relay writes: the browser never has it.
use runique::{
    axum::{
        body::Body,
        http::{self, HeaderValue, header},
    },
    prelude::tracing,
    tower_sessions::{Session, session::Error},
};

/// Where Runique's session holds the key.
const HELD_AS: &str = "kotbo_session";

/// The cookies the bot reads the key in (its `sessionStore.ts`).
const BOT_COOKIES: [&str; 2] = ["__Host-kotbo_session", "kotbo_session"];

/// The key of the member's data in Redis; `None` for a visitor.
pub async fn key_in(session: &Session) -> Result<Option<String>, Error> {
    session.get(HELD_AS).await
}

pub async fn keep_key(session: &Session, key: &str) -> Result<(), Error> {
    session.insert(HELD_AS, key).await
}

/// Puts the visitor's key in the cookies of a request the bot gets. One the
/// browser sent itself is dropped: only Runique tells who is signed in.
pub(super) async fn show_to_bot(request: &mut http::Request<Body>) {
    let session = request.extensions().get::<Session>().cloned();
    let key = match session {
        Some(session) => key_in(&session).await.unwrap_or_else(|error| {
            tracing::error!(%error, "session illisible, visiteur annoncé au bot sans elle");
            None
        }),
        None => None,
    };
    let headers = request.headers_mut();
    let mut cookies: Vec<String> = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .map(str::trim)
        .filter(|cookie| {
            let name = cookie.split('=').next().unwrap_or_default().trim_end();
            !cookie.is_empty() && !BOT_COOKIES.contains(&name)
        })
        .map(str::to_string)
        .collect();
    // The first name the bot looks for.
    cookies.extend(key.map(|key| format!("{}={key}", BOT_COOKIES[0])));
    headers.remove(header::COOKIE);
    if !cookies.is_empty()
        && let Ok(value) = HeaderValue::from_str(&cookies.join("; "))
    {
        headers.insert(header::COOKIE, value);
    }
}
