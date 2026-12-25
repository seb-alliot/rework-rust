//! Where an invitation leads to.
use tools::page::page_links::link_to;

/// What the advanced reading puts in place of a missing invitation code.
const UNKNOWN_INVITE: &str = "inconnu";

/// The sheet of the invitation `code`, when the bot knows it.
pub fn invite_sheet(guild_id: &str, code: &str) -> Option<String> {
    (!code.is_empty() && code != UNKNOWN_INVITE).then(|| {
        format!(
            "{}?invite={}",
            link_to(guild_id, "/invitations"),
            urlencoding::encode(code)
        )
    })
}
