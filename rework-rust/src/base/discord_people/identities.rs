//! Who the members of a server are to those who read a page: the name they
//! show and their picture. The bot keeps what it sees of each member in
//! `member_profiles`; Discord is only asked for those it never saw.
use std::sync::OnceLock;

use runique::{prelude::*, tokio::task::JoinSet};

use base_database::data_server::data_server;
use base_discord::server_content::server::{self, Member, Server, User};
use entities_servers::member_profile as profile;

/// Where Discord keeps the pictures.
pub const IMAGES: &str = "https://cdn.discordapp.com";
/// Discord is asked about that many members at most for one page, unless
/// `main` says otherwise: it limits how often it can be, and the others keep
/// their identifier for a name.
const USUAL_MOST_ASKED: usize = 10;

/// Set once by `main`, before the first page is served.
static MOST_ASKED: OnceLock<usize> = OnceLock::new();

/// Sets how many members Discord is asked about for one page. Only the first
/// call counts.
pub fn ask_about_at_most(members: usize) {
    let _ = MOST_ASKED.set(members);
}

/// How many members Discord may be asked about for one page.
pub fn most_asked() -> usize {
    *MOST_ASKED.get().unwrap_or(&USUAL_MOST_ASKED)
}

pub struct Identity {
    pub name: String,
    pub avatar_url: Option<String>,
}

/// The name and the picture of `user_id` among `identities`, `None` for what
/// isn't known or is empty.
pub fn name_and_picture<'a>(
    identities: &'a HashMap<String, Identity>,
    user_id: &str,
) -> (Option<&'a str>, Option<&'a str>) {
    let written = |text: &'a str| Some(text).filter(|text| !text.is_empty());
    identities.get(user_id).map_or((None, None), |who| {
        let picture = who.avatar_url.as_deref().and_then(written);
        (written(&who.name), picture)
    })
}

/// Each of `user_ids` once, in their order.
pub fn once_each<'a>(user_ids: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = HashSet::new();
    user_ids
        .into_iter()
        .filter(|user_id| seen.insert(*user_id))
        .collect()
}

/// An animated picture is served moving, as the bot's library does.
pub fn image_format(hash: &str) -> &'static str {
    if hash.starts_with("a_") {
        "gif"
    } else {
        "webp"
    }
}

/// The picture of a member: the one they chose for the server, else their
/// account's; `None` for someone who never set one.
pub fn avatar_of(guild_id: &str, member: &Member, size: u16) -> Option<String> {
    let user_id = member.id();
    if let Some(hash) = member.avatar.as_deref() {
        let kind = image_format(hash);
        return Some(format!(
            "{IMAGES}/guilds/{guild_id}/users/{user_id}/avatars/{hash}.{kind}?size={size}"
        ));
    }
    account_avatar(&member.user, size)
}

/// The picture of an account, `None` for someone who never set one.
pub fn account_avatar(user: &User, size: u16) -> Option<String> {
    let hash = user.avatar.as_deref()?;
    let (user_id, kind) = (&user.id, image_format(hash));
    Some(format!(
        "{IMAGES}/avatars/{user_id}/{hash}.{kind}?size={size}"
    ))
}

/// [`avatar_of`], Discord's own for someone who never set one.
pub fn any_avatar_of(guild_id: &str, member: &Member, size: u16) -> String {
    avatar_of(guild_id, member, size).unwrap_or_else(|| usual_avatar(member.id()))
}

/// The picture Discord gives to an account without one.
pub fn usual_avatar(user_id: &str) -> String {
    let id: u64 = user_id.parse().unwrap_or(0);
    format!("{IMAGES}/embed/avatars/{}.png", (id >> 22) % 6)
}

/// The picture kept in `member_profiles`, asked in `size` pixels: the size is
/// part of its address, and the bot keeps them in 256. Left as it is when it
/// isn't one a member chose.
pub fn resized(address: String, size: u16) -> String {
    let is_chosen = address.starts_with(IMAGES) && !address.contains("/embed/avatars/");
    if !is_chosen {
        return address;
    }
    let (picture, asked) = address.split_once('?').unwrap_or((address.as_str(), ""));
    let mut sized = format!("{picture}?");
    for part in asked.split('&') {
        if !part.is_empty() && !part.starts_with("size=") {
            sized.push_str(part);
            sized.push('&');
        }
    }
    sized.push_str("size=");
    sized.push_str(&size.to_string());
    sized
}

/// The picture beside the tag of the server `guild_id`.
pub fn tag_badge(guild_id: &str, badge: &str) -> String {
    format!("{IMAGES}/clan-badges/{guild_id}/{badge}.png")
}

/// The icon of a server, `None` when it has none.
pub fn icon_of(server: &Server, size: u16) -> Option<String> {
    let hash = server.icon.as_deref()?;
    Some(server_icon(server.id(), hash, size))
}

/// The icon of a server in the format `kind`, still or not: some of the sites
/// that show it don't read every format.
pub fn still_icon_of(server: &Server, size: u16, kind: &str) -> Option<String> {
    let hash = server.icon.as_deref()?;
    Some(still_server_icon(server.id(), hash, size, kind))
}

/// The icon of the server `id` in the format `kind`, from its hash.
pub fn still_server_icon(id: &str, hash: &str, size: u16, kind: &str) -> String {
    format!("{IMAGES}/icons/{id}/{hash}.{kind}?size={size}")
}

/// The icon of the server `id`, from its hash.
pub fn server_icon(id: &str, hash: &str, size: u16) -> String {
    let kind = image_format(hash);
    format!("{IMAGES}/icons/{id}/{hash}.{kind}?size={size}")
}

/// The banner of a server, `None` when it has none.
pub fn banner_of(server: &Server, size: u16) -> Option<String> {
    let hash = server.banner.as_deref()?;
    let (id, kind) = (server.id(), image_format(hash));
    Some(format!("{IMAGES}/banners/{id}/{hash}.{kind}?size={size}"))
}

/// The banner of an account, `None` for someone who never set one.
pub fn account_banner(user: &User, size: u16) -> Option<String> {
    let hash = user.banner.as_deref()?;
    let (id, kind) = (&user.id, image_format(hash));
    Some(format!("{IMAGES}/banners/{id}/{hash}.{kind}?size={size}"))
}

/// The banner a member chose for the server `guild_id` alone.
pub fn member_banner(guild_id: &str, member: &Member, size: u16) -> Option<String> {
    let hash = member.banner.as_deref()?;
    let (id, kind) = (member.id(), image_format(hash));
    Some(format!(
        "{IMAGES}/guilds/{guild_id}/users/{id}/banners/{hash}.{kind}?size={size}"
    ))
}

/// The picture behind the invitations of a server, `None` when it has none.
pub fn splash_of(server: &Server, size: u16) -> Option<String> {
    let hash = server.splash.as_deref()?;
    let id = server.id();
    Some(format!("{IMAGES}/splashes/{id}/{hash}.webp?size={size}"))
}

/// The name a server and its icon, for a public page: `None` for a server
/// the bot isn't in or when Discord doesn't answer.
pub async fn of_server(guild_id: &str, size: u16) -> Option<(String, Option<String>)> {
    let known = server::server(guild_id).await.ok()?;
    let known = (*known).as_ref()?;
    Some((known.name.clone(), icon_of(known, size)))
}

/// [`of_server`] for several servers at once, by identifier; those it doesn't know are
/// left out.
pub async fn of_servers(
    guild_ids: &[&str],
    size: u16,
) -> HashMap<String, (String, Option<String>)> {
    let mut asked = JoinSet::new();
    for guild_id in guild_ids {
        let guild_id = (*guild_id).to_string();
        asked.spawn(async move {
            let known = of_server(&guild_id, size).await;
            known.map(|known| (guild_id, known))
        });
    }
    asked.join_all().await.into_iter().flatten().collect()
}

/// Who `user_ids` are on the server, by identifier. Someone neither the bot
/// nor Discord knows is left out.
pub async fn of_members(
    db: &ADb,
    guild_id: &str,
    user_ids: &[&str],
    size: u16,
) -> Result<HashMap<String, Identity>, DbErr> {
    let mut identities = HashMap::new();
    if user_ids.is_empty() {
        return Ok(identities);
    }
    let data_id = data_server(db, guild_id).await;
    let profiles = search!(profile::Entity => GuildId eq data_id, UserId in (user_ids))
        .into_select()
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::DisplayName,
            profile::Column::GlobalName,
            profile::Column::AvatarUrl,
        ])
        .into_tuple::<(String, Option<String>, Option<String>, Option<String>)>()
        .all(db)
        .await?;
    for (user_id, shown_name, account_name, avatar_url) in profiles {
        let name = [shown_name, account_name]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty());
        if let Some(name) = name {
            let avatar_url = avatar_url.map(|address| resized(address, size));
            identities.insert(user_id, Identity { name, avatar_url });
        }
    }

    let unknown: Vec<&str> = user_ids
        .iter()
        .copied()
        .filter(|id| !identities.contains_key(*id))
        .take(most_asked())
        .collect();
    for user_id in unknown {
        // Kept for a moment and asked at Discord's pace (`server::member`).
        let Ok(asked) = server::member(guild_id, user_id).await else {
            break;
        };
        if let Some(member) = (*asked).as_ref() {
            let identity = Identity {
                name: member.shown_name().to_string(),
                avatar_url: avatar_of(guild_id, member, size),
            };
            identities.insert(user_id.to_string(), identity);
        }
    }
    Ok(identities)
}

/// The account names of `user_ids`, by identifier. Someone neither the bot nor
/// Discord knows is left out.
pub async fn account_names(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_ids: &[&str],
) -> Result<HashMap<String, String>, DbErr> {
    let known: Vec<(String, Option<String>)> = search!(profile::Entity =>
        GuildId eq data_id, UserId in (user_ids))
    .into_select()
    .select_only()
    .columns([profile::Column::UserId, profile::Column::Username])
    .into_tuple()
    .all(db)
    .await?;
    let mut names: HashMap<String, String> = known
        .into_iter()
        .filter_map(|(user_id, name)| Some((user_id, name.filter(|name| !name.is_empty())?)))
        .collect();
    let unknown: Vec<&str> = user_ids
        .iter()
        .copied()
        .filter(|user_id| !names.contains_key(*user_id))
        .take(most_asked())
        .collect();
    for user_id in unknown {
        // Most often just asked for the name they show, and still kept.
        let Ok(asked) = server::member(guild_id, user_id).await else {
            break;
        };
        if let Some(member) = (*asked).as_ref() {
            names.insert(user_id.to_string(), member.user.username.clone());
        }
    }
    Ok(names)
}

pub async fn server_name(guild_id: &str) -> String {
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    server.map_or_else(String::new, |server| server.name.clone())
}
