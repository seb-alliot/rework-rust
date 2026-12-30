//! What a message holds that the server refuses: an emoji, a sticker, or one that comes
//! from another server it refuses.
// Bot: emojiBanService.ts, `findHits`.
use runique::prelude::{Deserialize, Duration, HashSet, LazyLock, Regex, tracing};
use twilight_model::channel::message::sticker::MessageSticker;

use crate::message_filters::short_memory::ShortMemory;
use base_discord::{
    DiscordError,
    requests::{
        api::as_bot,
        recent::{Recent, STALE_TTL},
    },
    server_content::expressions,
};
use entities_protection::emoji_ban_rule::Model as Ban;
use guild_automod::formulaires::emoji_ban::{UNICODE, key_in};

const EMOJI: &str = "EMOJI";
const STICKER: &str = "STICKER";
/// All the emojis and the stickers of a server.
const SOURCE: &str = "SOURCE_GUILD";

static CUSTOM_EMOJI: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"<a?:([A-Za-z0-9_]+):([0-9]{17,20})>"));

/// An emoji with all that is drawn with it: its colour of skin, the others it is joined to.
static USUAL_EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    const WITH: &str = r"[\p{Grapheme_Extend}\p{Emoji_Modifier}\x{200D}]*";
    pattern(&format!(
        r"\p{{Extended_Pictographic}}(?:{WITH}\x{{200D}}\p{{Extended_Pictographic}})*{WITH}|[\x{{1F1E6}}-\x{{1F1FF}}]{{2}}{WITH}|[0-9#*]\x{{FE0F}}?\x{{20E3}}{WITH}"
    ))
});

/// The emojis of the servers refused.
static EMOJIS_OF: LazyLock<Recent<HashSet<String>>> =
    LazyLock::new(|| Recent::new(Duration::from_secs(300), STALE_TTL));

/// The server each sticker comes from; `None` for those of Discord.
static STICKERS_FROM: LazyLock<ShortMemory<Option<String>>> =
    LazyLock::new(|| ShortMemory::new(Duration::from_secs(24 * 3600)));

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the patterns of the emojis are valid")
}

/// Something refused, and how the journals call it.
pub struct Found<'a> {
    pub ban: &'a Ban,
    pub label: String,
}

pub async fn in_message<'a>(
    content: &str,
    stickers: &[MessageSticker],
    bans: &'a [Ban],
) -> Vec<Found<'a>> {
    let refused =
        |kind: &str, key: &str| bans.iter().find(|ban| ban.kind == kind && ban.key == key);
    let mut found = Vec::new();
    let mut add = |ban: Option<&'a Ban>, label: String| {
        found.extend(ban.map(|ban| Found { ban, label }));
    };

    let mut seen = HashSet::new();
    for custom in CUSTOM_EMOJI.captures_iter(content) {
        let (name, id) = (&custom[1], &custom[2]);
        if !seen.insert(id.to_string()) {
            continue;
        }
        add(refused(EMOJI, id), format!(":{name}:"));
        if let Some(source) = source_of_emoji(id, bans).await {
            add(Some(source), format!(":{name}: ({})", name_of(source)));
        }
    }

    let usual = CUSTOM_EMOJI.replace_all(content, " ");
    for emoji in USUAL_EMOJI.find_iter(&usual) {
        let key = key_in(UNICODE, emoji.as_str());
        if let Some(key) = key.filter(|key| seen.insert(key.clone())) {
            add(refused(UNICODE, &key), key);
        }
    }

    let has_sources = bans.iter().any(|ban| ban.kind == SOURCE);
    for sticker in stickers {
        let (id, name) = (sticker.id.to_string(), sticker.name.as_str());
        add(refused(STICKER, &id), format!("sticker {name}"));
        if has_sources
            && let Some(source_id) = source_of_sticker(&id).await
            && let Some(source) = refused(SOURCE, &source_id)
        {
            add(
                Some(source),
                format!("sticker {name} ({})", name_of(source)),
            );
        }
    }
    found
}

fn name_of(source: &Ban) -> &str {
    source.name.as_deref().unwrap_or(&source.key)
}

/// The refused server the emoji comes from. Discord doesn't tell whose an emoji is: only
/// the servers Kotbo is in can be known.
async fn source_of_emoji<'a>(emoji_id: &str, bans: &'a [Ban]) -> Option<&'a Ban> {
    for source in bans.iter().filter(|ban| ban.kind == SOURCE) {
        let guild_id = source.key.as_str();
        match EMOJIS_OF.get(guild_id, false, emojis_of(guild_id)).await {
            Ok(emojis) if emojis.contains(emoji_id) => return Some(source),
            Ok(_) => {}
            Err(error) => {
                tracing::warn!(%error, guild_id, "emojis d'un serveur interdit illisibles");
            }
        }
    }
    None
}

async fn emojis_of(guild_id: &str) -> Result<HashSet<String>, DiscordError> {
    match expressions::emojis(guild_id).await {
        Ok(emojis) => Ok(emojis.into_iter().map(|emoji| emoji.id).collect()),
        // Kotbo isn't there.
        Err(DiscordError::Refused(403 | 404)) => Ok(HashSet::new()),
        Err(error) => Err(error),
    }
}

async fn source_of_sticker(sticker_id: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Sticker {
        guild_id: Option<String>,
    }

    if let Some(source) = STICKERS_FROM.recall(sticker_id) {
        return (*source).clone();
    }
    let source = match as_bot::<Sticker>(&format!("/stickers/{sticker_id}")).await {
        Ok(sticker) => sticker.guild_id,
        Err(DiscordError::Refused(403 | 404)) => None,
        Err(error) => {
            tracing::warn!(%error, sticker_id, "origine d'un sticker inconnue");
            return None;
        }
    };
    STICKERS_FROM.keep(sticker_id, source.clone());
    source
}
