//! The profile of someone the database doesn't know yet (`memberProfileIdentity` in the
//! bot).
use runique::prelude::*;

use crate::identities::avatar_of;
use base_discord::server_content::server::Member;
use base_writing::{format::created_at_of_id, sent_values::date_in};
use entities_servers::member_profile::ActiveModel;

/// The size the bot keeps the pictures in.
const PICTURE: u16 = 256;

/// As Discord shows them, without the server nor the member it is for.
pub fn profile_of(guild_id: &str, member: &Member) -> ActiveModel {
    let user = &member.user;
    ActiveModel {
        user_tag: Set(Some(user.tag())),
        username: Set(Some(user.username.clone())),
        global_name: Set(user.global_name.clone()),
        display_name: Set(Some(member.shown_name().to_string())),
        avatar_url: Set(avatar_of(guild_id, member, PICTURE)),
        is_bot: Set(user.bot),
        account_created_at: Set(created_at_of_id(&user.id)),
        guild_joined_at: Set(member.joined_at.as_deref().and_then(date_in)),
        ..Default::default()
    }
}
