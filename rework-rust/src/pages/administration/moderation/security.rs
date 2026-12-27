//! `/admin/security`: who has a hand on every server, and who is kept out of
//! them all, as `admin/Security.svelte`.
use runique::prelude::*;

use administration_frame::{console::Console, figures::discord_image, visit::Visit};
use administration_moderation::accounts;
use base_settings::SETTINGS;
use tools::{
    answers::route_answers::read_long_answer_or_say,
    people::initial_avatars::initial_of,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text, text_with},
    },
};

const TEMPLATE: &str = "pages/administration/security.html";
const PATH: &str = "/admin/security";

const TEXTS: &[&str] = &[
    "asec_admin_added",
    "asec_blacklist_added",
    "asec_blacklist_removed",
    "cns_sec_admin_id",
    "cns_sec_admin_id_ph",
    "cns_sec_admins",
    "cns_sec_admins_about",
    "cns_sec_admins_none",
    "cns_sec_ban",
    "cns_sec_banned",
    "cns_sec_banned_about",
    "cns_sec_banned_id",
    "cns_sec_banned_none",
    "cns_sec_banned_question",
    "cns_sec_creator",
    "cns_sec_reason",
    "cns_sec_reason_ph",
    "cns_sec_remove",
    "cns_sec_revoke",
    "common_add",
    "d7_loading_error",
];

#[derive(Default, Deserialize)]
struct Admins {
    admins: Vec<Account>,
}

#[derive(Default, Deserialize)]
struct Banned {
    blacklist: Vec<Account>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    user_id: String,
    username: String,
    avatar_url: Option<String>,
    /// Only for who is kept out.
    reason: Option<String>,
}

/// What `pages/administration/security.html` shows.
#[derive(Serialize)]
struct SecurityPage {
    /// Why there are no lists.
    failure: Option<String>,
    admins: Vec<Line>,
    admin_count: String,
    banned: Vec<Line>,
    banned_count: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Line {
    id: String,
    name: String,
    initial: String,
    avatar: Option<String>,
    reason: String,
    /// The owner of the bot keeps their access.
    is_creator: bool,
    /// What taking the access back is called, asks and says once done.
    revoke: String,
    revoke_question: String,
    revoked: String,
}

pub async fn security(visit: Visit) -> Response {
    let (admins, banned) = tokio::join!(
        read_long_answer_or_say::<Admins>(accounts::read_admins(visit.engine(), visit.admin())),
        read_long_answer_or_say::<Banned>(accounts::read_blacklist(visit.engine(), visit.admin())),
    );
    let read = admins.and_then(|admins| Ok((admins, banned?)));
    let ((admins, banned), failure) = match read {
        Ok(lists) => (lists, None),
        Err(why) => (Default::default(), Some(why)),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_sec_desc"));
    let page = SecurityPage {
        failure,
        admin_count: number(admins.admins.len() as i64),
        admins: admins.admins.into_iter().map(Line::of).collect(),
        banned_count: number(banned.blacklist.len() as i64),
        banned: banned.blacklist.into_iter().map(Line::of).collect(),
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "security", &page).await
}

impl Line {
    fn of(account: Account) -> Self {
        let name = [("name", account.username.as_str())];
        Self {
            initial: initial_of(&account.username),
            avatar: discord_image(account.avatar_url.as_deref()),
            reason: account.reason.unwrap_or_default(),
            is_creator: SETTINGS.discord_owner_id.as_ref() == Some(&account.user_id),
            revoke: text_with("cns_sec_revoke_named", &name),
            revoke_question: text_with("cns_sec_revoke_question", &name),
            revoked: text_with("asec_access_revoked", &name),
            id: account.user_id,
            name: account.username,
        }
    }
}
