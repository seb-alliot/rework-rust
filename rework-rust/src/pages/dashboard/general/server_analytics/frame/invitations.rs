//! Where an invitation leads to.
use tools::{page::page_links::link_to, writing::translated_texts::text};

/// What the advanced reading puts in place of a missing invitation code.
const UNKNOWN_INVITE: &str = "inconnu";

/// The invitation `code` as a page writes it.
pub fn shown_code(code: &str) -> String {
    if code == UNKNOWN_INVITE {
        text("da_unknown")
    } else {
        code.to_string()
    }
}

/// The sheet of the invitation `code`, when the bot knows it.
pub fn invite_sheet(guild_id: &str, code: &str) -> Option<String> {
    (!code.is_empty() && code != UNKNOWN_INVITE).then(|| {
        format!(
            "{}?invite={}",
            link_to(guild_id, "/invitations"),
            runique::urlencoding::encode(code)
        )
    })
}
