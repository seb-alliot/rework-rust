//! The servers one can aim at.
use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_automod::tag_automod::servers;
use guild_core::access::Own;
use tools::{
    answers::route_answers::{query_in, read_answer},
    writing::translated_texts::{text, text_with},
};

const SERVERS: &str = "pages/dashboard/security/_tag_servers.html";

/// `?q=`, and the server aimed at so far.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Searched {
    q: String,
    target_guild_id: String,
}

/// `/tag-automod/search`.
#[derive(Default, Deserialize)]
struct Found {
    servers: Vec<Known>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Known {
    guild_id: String,
    name: String,
    icon_url: Option<String>,
    tag: Option<String>,
    badge_url: Option<String>,
    holders: i64,
    fleet_blocks: i64,
    unlisted: bool,
}

/// What `_tag_servers.html` shows.
#[derive(Serialize)]
struct Servers {
    said: String,
    nothing: String,
    label: String,
    list: Vec<Offered>,
}

#[derive(Serialize)]
struct Offered {
    id: String,
    /// The name the rule keeps.
    name: String,
    icon_url: Option<String>,
    initials: String,
    title: String,
    tag: Option<String>,
    badge_url: Option<String>,
    about: String,
    is_picked: bool,
}

/// `GET /security/filters/tags/servers`: those the search names, for the assistant.
pub async fn search_servers(
    Query(asked): Query<Searched>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let searched = asked.q.trim();
    let path = format!(
        "/tag-automod/search?q={}",
        runique::urlencoding::encode(searched)
    );
    let found = read_answer::<Found>(async {
        let own = Own(visit.member.clone());
        servers::read_found(visit.engine(), own, query_in(&path)?).await
    });
    let found = found.await.unwrap_or_default();
    let is_search = !searched.is_empty();
    let shown = Servers {
        said: text(if is_search {
            "tam_wiz_search_results"
        } else {
            "tam_wiz_search_default"
        }),
        nothing: text(if is_search {
            "tam_wiz_search_empty"
        } else {
            "tam_wiz_search_none_here"
        }),
        label: text("tam_wiz_search_label"),
        list: found
            .servers
            .into_iter()
            .map(|server| offered_server(server, &asked.target_guild_id))
            .collect(),
    };
    Ok(render_page(request, SERVERS, None, "servers", &shown))
}

fn offered_server(server: Known, picked: &str) -> Offered {
    let mut about = if server.unlisted {
        text_with("tam_wiz_unlisted_hint", &[("id", &server.guild_id)])
    } else if server.holders > 0 {
        text_with("tam_wiz_holders", &[("count", &server.holders.to_string())])
    } else {
        text("tam_wiz_no_holders")
    };
    if server.fleet_blocks > 0 {
        let count = server.fleet_blocks.to_string();
        let blocks = text_with("tam_fleet_blocks", &[("count", &count)]);
        about = format!("{about} · {blocks}");
    }
    let (initials, title) = if server.unlisted {
        ("ID".to_string(), text("tam_wiz_unlisted_name"))
    } else {
        (server.name.chars().take(2).collect(), server.name.clone())
    };
    Offered {
        is_picked: server.guild_id == picked,
        id: server.guild_id,
        name: server.name,
        icon_url: server.icon_url,
        initials,
        title,
        tag: server.tag,
        badge_url: server.badge_url,
        about,
    }
}
