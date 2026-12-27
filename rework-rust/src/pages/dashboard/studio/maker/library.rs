//! The emojis of the server, where the rows made here are put together again.
use std::collections::BTreeMap;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{PATH, RoleChoice, StudioTool, given_roles, show_tool};
use base_web::response::Failure;
use dashboard_frame::{
    communication::answers::from_bot,
    visit::member_visit::{OwnVisit, Visit},
};
use forms_studio::EmojiDeletion;
use tools::{
    forms::htmx_forms::{accepted, is_from_htmx, leaving_for, refused, saying_failed},
    page::page_links::link_to,
    writing::translated_texts::text_with,
};

/// The emojis of the server, as the bot lists them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ServerEmojis {
    emojis: Vec<Emoji>,
    pub slots: Slots,
    pub can_upload: bool,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(super) struct Slots {
    pub total: u32,
    #[serde(rename(deserialize = "staticUsed"))]
    pub used: u32,
}

#[derive(Deserialize)]
struct Emoji {
    id: String,
    name: String,
    animated: bool,
    url: String,
    mention: String,
}

/// As the component `studio_emoji_library` takes it.
#[derive(Default, Serialize)]
pub(super) struct Library {
    slots: Option<String>,
    can_delete: bool,
    roles: Vec<RoleChoice>,
    role_icon_address: String,
    delete_address: String,
    groups: Vec<Row>,
    singles: Vec<Single>,
}

/// The tiles of a badge or of a word.
#[derive(Serialize)]
struct Row {
    prefix: String,
    block: String,
    tiles: Vec<Tile>,
    deletion: Deletion,
}

#[derive(Serialize)]
struct Tile {
    id: String,
    name: String,
    url: String,
}

#[derive(Serialize)]
struct Single {
    id: String,
    name: String,
    url: String,
    mention: String,
    is_animated: bool,
    deletion: Deletion,
}

#[derive(Serialize)]
struct Deletion {
    title: String,
    text: String,
}

impl Library {
    pub async fn ask(visit: &Visit) -> Self {
        let (server, roles) =
            tokio::join!(visit.ask_bot::<ServerEmojis>("/emojis"), given_roles(visit));
        let guild_id = visit.guild_id();
        let mut library = Self {
            roles,
            role_icon_address: super::role_icon_address(guild_id),
            delete_address: link_to(guild_id, &format!("{PATH}/emojis/delete")),
            ..Self::default()
        };
        if let Some(server) = server {
            let used = server.slots.used.to_string();
            let total = server.slots.total.to_string();
            library.slots = Some(text_with(
                "studio_lib_slots",
                &[("used", &used), ("total", &total)],
            ));
            library.can_delete = server.can_upload;
            library.sort(server.emojis);
        }
        library
    }

    /// `kotbo_0`, `kotbo_1`… are a row when none is missing; the others stay alone.
    fn sort(&mut self, emojis: Vec<Emoji>) {
        let mut rows: BTreeMap<String, Vec<(usize, Emoji)>> = BTreeMap::new();
        let mut order: Vec<String> = Vec::new();
        for emoji in emojis {
            let Some((prefix, at)) = place_in_row(&emoji.name) else {
                self.singles.push(Single::from(emoji));
                continue;
            };
            let prefix = prefix.to_string();
            if !rows.contains_key(&prefix) {
                order.push(prefix.clone());
            }
            rows.entry(prefix).or_default().push((at, emoji));
        }
        for prefix in order {
            let mut tiles = rows.remove(&prefix).unwrap_or_default();
            tiles.sort_by_key(|(at, _)| *at);
            let is_whole = tiles.len() >= 2
                && tiles
                    .iter()
                    .enumerate()
                    .all(|(wanted, (at, _))| *at == wanted);
            let tiles = tiles.into_iter().map(|(_, emoji)| emoji);
            if is_whole {
                self.groups.push(Row::of(prefix, tiles.collect()));
            } else {
                self.singles.extend(tiles.map(Single::from));
            }
        }
    }
}

/// `("kotbo", 3)` for `kotbo_3`.
fn place_in_row(name: &str) -> Option<(&str, usize)> {
    let (prefix, at) = name.rsplit_once('_')?;
    let is_number = matches!(at.len(), 1 | 2) && at.bytes().all(|byte| byte.is_ascii_digit());
    if prefix.is_empty() || !is_number {
        return None;
    }
    Some((prefix, at.parse().ok()?))
}

impl Row {
    fn of(prefix: String, emojis: Vec<Emoji>) -> Self {
        Self {
            block: emojis.iter().map(|emoji| emoji.mention.as_str()).collect(),
            deletion: Deletion::of(&prefix, emojis.len()),
            tiles: emojis
                .into_iter()
                .map(|Emoji { id, name, url, .. }| Tile { id, name, url })
                .collect(),
            prefix,
        }
    }
}

impl From<Emoji> for Single {
    fn from(emoji: Emoji) -> Self {
        Self {
            deletion: Deletion::of(&emoji.name, 1),
            id: emoji.id,
            name: emoji.name,
            url: emoji.url,
            mention: emoji.mention,
            is_animated: emoji.animated,
        }
    }
}

impl Deletion {
    fn of(name: &str, count: usize) -> Self {
        Self {
            title: text_with("studio_delete_title", &[("name", name)]),
            text: text_with("studio_delete_desc", &[("count", &count.to_string())]),
        }
    }
}

/// `POST /studio/emojis/delete`: one after the other, as Discord limits how many go at
/// once; the first refusal stops them. Answers with the library as it is then.
pub async fn delete_emojis(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let back = link_to(visit.guild_id(), &format!("{PATH}?tool=library"));
    let form = match accepted::<EmojiDeletion>(&request, EmojiDeletion::NAME).await {
        Ok(form) => form,
        Err(why) => return Ok(refused(&request, why, &back).await),
    };
    let mut refusal = None;
    for id in form.ids() {
        let path = format!("/emojis/{id}");
        if let Err(why) = visit.send_to_bot(Method::DELETE, &path, &Value::Null).await {
            refusal = Some(from_bot(why));
            break;
        }
    }
    if !is_from_htmx(&request.headers) {
        return Ok(match refusal {
            Some(why) => refused(&request, why, &back).await,
            None => leaving_for(&request, &back),
        });
    }
    let library = StudioTool::Library(Library::ask(&visit).await);
    let shown = show_tool(request, visit.guild_id(), &library);
    Ok(match refusal {
        Some(Failure::Refused(_, said)) => {
            saying_failed(shown, said["error"].as_str().unwrap_or_default())
        }
        Some(why) => return Err(why),
        None => shown,
    })
}
