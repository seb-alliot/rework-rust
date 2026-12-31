//! The emojis of other servers. Where they aren't allowed, Discord refuses nothing: it
//! leaves only their name in the text. Their pictures go with it then.
use runique::prelude::*;

use super::destinations::Destination;
use base_discord::{
    requests::attached_files::{AttachedFile, DistantFile, downloaded},
    rights::{bot_rights, permissions::USE_EXTERNAL_EMOJIS},
    server_content::expressions,
};
use base_memory::short_memory::ShortMemory;

/// The pictures joined to a message at the most.
const MOST_PICTURES: usize = 5;

static WRITTEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<(a?):(\w+):(\d+)>").expect("the pattern is valid"));

/// The channels where Discord was seen to take emojis away: that settles it, whatever the
/// permissions say. Seen again at each message, forgotten once they are allowed.
static STRIPPED: LazyLock<ShortMemory<()>> =
    LazyLock::new(|| ShortMemory::new(Duration::from_secs(24 * 3600)));
static WARNED: LazyLock<ShortMemory<()>> =
    LazyLock::new(|| ShortMemory::new(Duration::from_secs(600)));

pub struct Pictures {
    pub files: Vec<AttachedFile>,
    /// The first one, for an embed.
    pub address: String,
    /// Whether they say all the text does.
    pub is_whole_text: bool,
}

/// A webhook may what everybody may in the channel, the bot what its roles let it. When
/// Discord doesn't tell, the text is left alone.
async fn are_allowed(to: &Destination) -> bool {
    if STRIPPED.recall(&to.channel_id).is_some() {
        return false;
    }
    let Some(server) = to.server() else {
        return true;
    };
    if to.is_by_webhook {
        let channel = server.channel(server.channel_around(&to.channel_id));
        return channel.is_none_or(|channel| server.everyone_may(channel, USE_EXTERNAL_EMOJIS));
    }
    let needed = [("UseExternalEmojis", USE_EXTERNAL_EMOJIS)];
    let rights = bot_rights::on_server(&to.guild_id).await;
    rights.is_none_or(|rights| rights.lacks_in(server, &to.channel_id, &needed).is_empty())
}

/// The pictures of the emojis `text` would lose there; `None` when it loses none.
pub async fn lost_in(text: &str, to: &Destination) -> Option<Pictures> {
    if !WRITTEN.is_match(text) || are_allowed(to).await {
        return None;
    }
    let own = expressions::emojis(&to.guild_id).await;
    let own: HashSet<String> = own
        .inspect_err(|error| tracing::warn!(%error, "émojis d'un serveur illisibles"))
        .ok()?
        .into_iter()
        .map(|emoji| emoji.id)
        .collect();
    let mut seen = HashSet::new();
    let mut lost = Vec::new();
    let mut has_own = false;
    for emoji in WRITTEN.captures_iter(text) {
        let (name, id) = (&emoji[2], emoji.get(3)?.as_str());
        if own.contains(id) {
            has_own = true;
        } else if seen.insert(id) {
            let ending = if emoji[1].is_empty() { "png" } else { "gif" };
            lost.push(DistantFile {
                name: format!("{name}.{ending}"),
                url: format!("https://cdn.discordapp.com/emojis/{id}.{ending}?size=64"),
                size: 0,
            });
        }
    }
    let is_whole_text =
        !has_own && lost.len() <= MOST_PICTURES && WRITTEN.replace_all(text, "").trim().is_empty();
    lost.truncate(MOST_PICTURES);
    let address = lost.first()?.url.clone();
    let files = downloaded(&lost).await;
    let files = files
        .inspect_err(|error| tracing::warn!(%error, "images d'émojis illisibles"))
        .ok()?;
    Some(Pictures {
        files,
        address,
        is_whole_text,
    })
}

/// Notices the emojis Discord took away from the text it kept.
pub fn notice_lost(sent: &str, kept: &str, to: &Destination) {
    let lost: Vec<&str> = WRITTEN
        .captures_iter(sent)
        .filter(|emoji| !kept.contains(&emoji[0]))
        .filter_map(|emoji| Some(emoji.get(2)?.as_str()))
        .collect();
    if lost.is_empty() {
        return;
    }
    let channel_id = to.channel_id.as_str();
    STRIPPED.keep(channel_id, ());
    if WARNED.recall(channel_id).is_some() {
        return;
    }
    WARNED.keep(channel_id, ());
    let everyone = to.server().and_then(|server| {
        let channel = server.channel(server.channel_around(channel_id))?;
        Some(server.everyone_may(channel, USE_EXTERNAL_EMOJIS))
    });
    tracing::warn!(
        guild_id = to.guild_id,
        channel_id,
        emojis = lost.join(", "),
        permis_a_tous = ?everyone,
        "Discord a retiré des émojis externes d'un message relayé",
    );
}
