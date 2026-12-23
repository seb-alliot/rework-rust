//! `/servers`: the Discord servers the member administers, with the bot or
//! without it, where it is added. The page speaks of no server in particular:
//! it has no menu around it. Its script reads the list at `/api/user/servers`,
//! which comes from Discord and may take a while.
mod texts;

use runique::{
    axum::{
        extract::{FromRequest, Request},
        http::Uri,
    },
    http::request::Request as Page,
    prelude::*,
};

use crate::{
    auth::signed_in::SignedIn,
    pages::dashboard::{
        shared::translated_texts::{Texts, texts},
        turned_away,
    },
};

const TEMPLATE: &str = "pages/my_servers.html";

/// What the script says: the names of the servers go in them.
const SAID: &[&str] = &[
    "bim_title",
    "bim_title_guild",
    "d7_no_server_found",
    "srv_add",
    "srv_add_first",
    "srv_add_named",
    "srv_admin",
    "srv_empty_with",
    "srv_list_unavailable",
    "srv_loading",
    "srv_owner",
    "srv_ready_all",
    "srv_ready_none",
    "srv_recent",
    "srv_refresh",
    "srv_refresh_failed",
    "srv_see_tab",
    "srv_sub_count",
    "srv_sub_first",
    "srv_tab_add",
    "srv_tab_with",
    "srv_title_first",
    "srv_title_list",
];

/// What `pages/my_servers.html` shows.
#[derive(Serialize)]
struct ServersPage {
    said: Texts,
    text: Texts,
}

pub async fn my_servers(
    uri: Uri,
    member: Result<SignedIn, Response>,
    request: Request,
) -> Response {
    if let Err(refusal) = member {
        return turned_away(refusal, &uri);
    }
    let mut page = match Page::from_request(request, &()).await {
        Ok(page) => page,
        Err(refused) => return refused,
    };
    let shown = ServersPage {
        said: texts(SAID),
        text: texts(texts::TEXTS),
    };
    page.context.insert("servers", &shown);
    match page.render(TEMPLATE) {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    }
}
