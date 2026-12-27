//! The older addresses of the dashboard's pages, which the Svelte dashboard
//! sends elsewhere too (`App.svelte`): a bookmark or an old link still leads
//! somewhere.
use runique::{
    axum::{http::Uri, response::Redirect},
    prelude::*,
};

use tools::page::page_links::link_to;

/// What follows `/dashboard/{guild_id}`, and where it now is.
const MOVED: &[(&str, &str)] = &[
    ("/absences", "/planning"),
    ("/meetings", "/planning/meeting"),
    ("/server-template", "/setup"),
    ("/satisfaction", "/tickets"),
    ("/predictions", "/pulse"),
    ("/widget", "/userSettings/widget"),
    ("/transcripts-list", "/tickets/transcripts"),
    ("/inbox", "/notifications"),
    ("/onboarding", "/"),
];

/// Before the security had its group (`SECURITY_LEGACY_REDIRECTS`): a tab after
/// the old address follows it, `/double-accounts/network` going to
/// `/security/accounts/network`.
const SECURITY: &[(&str, &str)] = &[
    ("/automod", "/security/filters"),
    ("/raid-protection", "/security/anti-raid"),
    ("/security-audit", "/security"),
    ("/double-accounts", "/security/accounts"),
    ("/detections", "/security/accounts/detections"),
    ("/nickname-moderation", "/security/filters/nicknames"),
    ("/sanctions", "/security/sanctions"),
    ("/appeals", "/security/sanctions/appeals"),
    ("/admin-lock", "/security/sanctions/admin-approval"),
    ("/security/verification", "/security/accounts/verification"),
    ("/security/filters/ai", "/security/aegis"),
];

/// `/module-settings/{module}`: the settings of a module, before each had its page.
const MODULE_SETTINGS: &[(&str, &str)] = &[
    ("regulation", "/regulation"),
    ("sanctions", "/security/sanctions"),
    ("logs", "/logs"),
    ("recruitment", "/recruitment"),
    ("tickets", "/tickets"),
    ("meetings", "/planning"),
    ("fun", "/fun"),
];

/// Whether `path`, without its server, is one of them.
pub fn is_former(path: &str) -> bool {
    let olds = MOVED.iter().chain(SECURITY).map(|(old, _)| *old);
    olds.chain(["/module-settings", "/partnerships", "/daily-algo"])
        .any(|old| path == old || path.starts_with(&format!("{old}/")))
}

#[derive(Deserialize)]
pub struct InPath {
    guild_id: String,
}

/// One of `MOVED`, `/inbox/…` included, or of `SECURITY`.
pub async fn moved(Path(InPath { guild_id }): Path<InPath>, uri: Uri) -> Redirect {
    let after = uri
        .path()
        .strip_prefix(&format!("/dashboard/{guild_id}"))
        .unwrap_or_default();
    let is_under = |old: &str| after == old || after.starts_with(&format!("{old}/"));
    let target = match SECURITY.iter().find(|(old, _)| is_under(old)) {
        Some((old, new)) => format!("{new}{}", &after[old.len()..]),
        None => MOVED
            .iter()
            .find(|(old, _)| is_under(old))
            .map_or("/", |(_, new)| new)
            .to_string(),
    };
    Redirect::to(&link_to(&guild_id, &target))
}

#[derive(Deserialize)]
pub struct ModulePath {
    guild_id: String,
    module: String,
}

pub async fn module_settings(Path(ModulePath { guild_id, module }): Path<ModulePath>) -> Redirect {
    let target = MODULE_SETTINGS
        .iter()
        .find(|(each, _)| *each == module)
        .map_or("/modules", |(_, page)| page);
    Redirect::to(&link_to(&guild_id, target))
}
