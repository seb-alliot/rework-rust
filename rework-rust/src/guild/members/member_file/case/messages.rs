//! The latest messages of the member, by channel, for those who moderate.
use runique::{prelude::*, regex::Captures, translation::tf, utils::aliases::ADb};

use base_cache::member_directory;
use base_discord::server_content::server::Server;
use base_writing::format::IsoDate;
use entities_measures::message_log::{Column, Entity};

const READ: u64 = 250;
const SHOWN_OF_CHANNEL: usize = 5;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct OfChannel {
    channel_id: String,
    channel_name: String,
    count: usize,
    last_message_at: IsoDate,
    recent_messages: Vec<Shown>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    id: String,
    channel_id: String,
    channel_name: String,
    content: String,
    date_iso: IsoDate,
    discord_url: String,
}

/// A message: its identifier, that of Discord, its channel, what it says and when.
type Message = (String, String, String, String, NaiveDateTime);

/// Those still there, the latest first.
pub(super) async fn read(db: &ADb, guild_id: &str, user_id: &str) -> Result<Vec<Message>, DbErr> {
    search!(Entity =>
        GuildId eq guild_id, AuthorId eq user_id, DeletedAt isnull, desc CreatedAt)
    .into_select()
    .limit(READ)
    .select_only()
    .columns([
        Column::Id,
        Column::MessageId,
        Column::ChannelId,
        Column::Content,
        Column::CreatedAt,
    ])
    .into_tuple()
    .all(db)
    .await
}

/// The channel written last comes first.
pub(super) async fn by_channel(
    engine: &AEngine,
    server: &Server,
    messages: Vec<Message>,
) -> Vec<OfChannel> {
    let guild_id = server.id();
    let mut channels: Vec<OfChannel> = Vec::new();
    for (id, message_id, channel_id, content, sent_at) in messages {
        let at = channels.iter().position(|of| of.channel_id == channel_id);
        let at = at.unwrap_or_else(|| {
            let name = server.channel(&channel_id).map(|found| found.name.as_str());
            let name = name.filter(|name| !name.is_empty());
            channels.push(OfChannel {
                channel_name: name.map_or_else(
                    || tf("api.unnamed_channel", &[&channel_id]),
                    |name| format!("#{name}"),
                ),
                channel_id: channel_id.clone(),
                count: 0,
                last_message_at: IsoDate(sent_at),
                recent_messages: Vec::new(),
            });
            channels.len() - 1
        });
        let of = &mut channels[at];
        of.count += 1;
        if of.recent_messages.len() < SHOWN_OF_CHANNEL {
            of.recent_messages.push(Shown {
                id,
                channel_name: of.channel_name.clone(),
                content,
                date_iso: IsoDate(sent_at),
                discord_url: format!(
                    "https://discord.com/channels/{guild_id}/{channel_id}/{message_id}"
                ),
                channel_id,
            });
        }
    }
    let shown = || channels.iter().flat_map(|of| &of.recent_messages);
    let names = names_in(
        engine,
        guild_id,
        shown().map(|shown| shown.content.as_str()),
    )
    .await;
    for shown in channels.iter_mut().flat_map(|of| &mut of.recent_messages) {
        shown.content = readable(server, &names, &shown.content);
    }
    channels
}

static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<(@!?|#|@&)([0-9]+)>").expect("a valid pattern"));

/// The names of the members mentioned in `contents`, by identifier.
async fn names_in(
    engine: &AEngine,
    guild_id: &str,
    contents: impl Iterator<Item = &str>,
) -> HashMap<String, String> {
    let mentioned: HashSet<String> = contents
        .flat_map(|content| MENTION.captures_iter(content))
        .filter(|found| found[1].starts_with('@') && &found[1] != "@&")
        .map(|found| found[2].to_string())
        .collect();
    let mentioned: Vec<&str> = mentioned.iter().map(String::as_str).collect();
    let known = member_directory::members(engine, guild_id, &mentioned).await;
    let names = known.into_iter().filter(|(_, member)| member.on_server);
    names
        .map(|(user_id, member)| (user_id, member.shown_name().to_string()))
        .collect()
}

/// `content` with the names in place of the identifiers.
fn readable(server: &Server, names: &HashMap<String, String>, content: &str) -> String {
    let named = |found: &Captures<'_>| {
        let id = &found[2];
        let (sign, name) = match &found[1] {
            "#" => ('#', server.channel(id).map(|channel| channel.name.as_str())),
            "@&" => {
                let role = server.roles.iter().find(|role| role.id == id);
                ('@', role.map(|role| role.name.as_str()))
            }
            _ => ('@', names.get(id).map(String::as_str)),
        };
        let name = name.filter(|name| !name.is_empty()).unwrap_or(id);
        format!("{sign}{name}")
    };
    MENTION.replace_all(content, named).into_owned()
}
