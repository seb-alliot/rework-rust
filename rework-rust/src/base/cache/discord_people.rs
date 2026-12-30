//! A member and their account as Discord describes them, for the pages that show them.
//! What checks a right or acts on somebody asks Discord itself.
use std::time::Duration;

use runique::prelude::AEngine;

use crate::from_discord::FromDiscord;
use base_discord::{
    DiscordError,
    server_content::server::{self, Member, User},
};

/// Their roles and what they may do change: not shown for long after Discord changed it.
const MEMBERS: FromDiscord = FromDiscord {
    fresh: Duration::from_secs(30),
    shown: Duration::from_secs(120),
};

/// A name, a picture and a banner.
const ACCOUNTS: FromDiscord = FromDiscord {
    fresh: Duration::from_secs(60),
    shown: Duration::from_secs(600),
};

/// The member `user_id` of the server; `None` for someone who isn't in it.
pub async fn shown_member(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
) -> Result<Option<Member>, DiscordError> {
    let key = format!("guild:{guild_id}:discord-member:{user_id}");
    let (guild_id, user_id) = (guild_id.to_owned(), user_id.to_owned());
    let ask = move || {
        let (guild_id, user_id) = (guild_id.clone(), user_id.clone());
        async move { server::ask_member(&guild_id, &user_id).await }
    };
    MEMBERS.read(engine, key, ask).await
}

/// The account `user_id`, on any server or none.
pub async fn shown_account(engine: &AEngine, user_id: &str) -> Result<Option<User>, DiscordError> {
    let key = format!("discord-account:{user_id}");
    let user_id = user_id.to_owned();
    let ask = move || {
        let user_id = user_id.clone();
        async move { server::ask_user(&user_id).await }
    };
    ACCOUNTS.read(engine, key, ask).await
}
