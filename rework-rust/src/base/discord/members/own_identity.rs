//! How the bot shows itself on one server.
use reqwest::Method;
use runique::prelude::Serialize;

use crate::{
    Refusal,
    requests::{api::change_or_why, checked_id},
};

/// What is `None` goes back to the bot's own. Pictures are written
/// `data:image/png;base64,…`; one that isn't said stays.
#[derive(Clone, Copy, Default, Serialize)]
pub struct OwnIdentity<'a> {
    #[serde(rename = "nick")]
    pub name: Option<&'a str>,
    pub bio: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar: Option<Option<&'a str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub banner: Option<Option<&'a str>>,
}

pub async fn set(guild_id: &str, identity: OwnIdentity<'_>) -> Result<(), Refusal> {
    let path = format!("/guilds/{}/members/@me", checked_id(guild_id)?);
    change_or_why(Method::PATCH, &path, &identity, "").await?;
    Ok(())
}
