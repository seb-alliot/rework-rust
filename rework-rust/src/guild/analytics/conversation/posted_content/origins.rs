//! Where the emojis and the stickers posted come from.
use runique::{prelude::*, utils::aliases::ADb};

use super::Posted;
use base_discord::server_content::expressions;
use entities_measures::discord_asset_source as asset;

const SERVERS_SHOWN: usize = 8;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEmoji<'a> {
    pub key: &'a str,
    /// `unicode`, `guild` or `external`.
    pub origin: &'a str,
    pub count: i64,
    pub name: Option<&'a str>,
    pub animated: bool,
    pub image_url: Option<String>,
    pub source_name: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSticker<'a> {
    pub key: &'a str,
    /// `guild`, `external` or `standard`.
    pub origin: &'a str,
    pub count: i64,
    pub name: Option<&'a str>,
    pub image_url: String,
    pub source_name: Option<&'a str>,
}

/// What comes from one server; those nobody knows are gathered without a name.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownOrigin<'a> {
    pub guild_id: Option<&'a str>,
    pub name: Option<&'a str>,
    pub count: i64,
    /// How many different emojis or stickers.
    pub items: usize,
}

/// What an emoji or a sticker of the server is on Discord.
struct Own {
    name: String,
    animated: bool,
}

/// What is known of the emojis and the stickers listed.
pub(super) struct Assets {
    found: HashMap<String, asset::Model>,
    own: HashMap<String, Own>,
    /// Discord answered for those of the server the database doesn't name.
    pub is_whole: bool,
}

impl Posted {
    /// The kind is written `emoji_guild`.
    fn origin(&self) -> &str {
        self.kind
            .split_once('_')
            .map_or("unicode", |(_, origin)| origin)
    }
}

impl Assets {
    pub async fn of(db: &ADb, guild_id: &str, lists: &[&Vec<Posted>]) -> Result<Self, DbErr> {
        let posted = || lists.iter().flat_map(|list| list.iter());
        let ids: HashSet<&str> = posted()
            .filter(|posted| posted.origin() != "unicode")
            .map(|posted| posted.key.as_str())
            .collect();
        let found: HashMap<String, asset::Model> = if ids.is_empty() {
            HashMap::new()
        } else {
            search!(asset::Entity => Id in (ids))
                .all(db)
                .await?
                .into_iter()
                .map(|asset| (asset.id.clone(), asset))
                .collect()
        };
        let lacks = |kind: &str| {
            posted().any(|posted| {
                posted.kind == kind
                    && found
                        .get(&posted.key)
                        .is_none_or(|asset| asset.name.is_none())
            })
        };

        let mut own = HashMap::new();
        let mut is_whole = true;
        if lacks("emoji_guild") || lacks("reaction_guild") {
            match expressions::emojis(guild_id).await {
                Ok(emojis) => own.extend(emojis.into_iter().map(|emoji| {
                    let (name, animated) = (emoji.name, emoji.animated);
                    (emoji.id, Own { name, animated })
                })),
                Err(_) => is_whole = false,
            }
        }
        if lacks("sticker_guild") {
            match expressions::stickers(guild_id).await {
                Ok(stickers) => own.extend(stickers.into_iter().map(|sticker| {
                    let name = sticker.name;
                    let animated = false;
                    (sticker.id, Own { name, animated })
                })),
                Err(_) => is_whole = false,
            }
        }
        Ok(Self {
            found,
            own,
            is_whole,
        })
    }

    fn name(&self, id: &str) -> Option<&str> {
        let known = self.found.get(id).and_then(|asset| asset.name.as_deref());
        known.or_else(|| Some(self.own.get(id)?.name.as_str()))
    }

    /// The server it comes from, `here` for its own.
    fn source<'a>(&'a self, posted: &Posted, here: Option<&'a str>) -> Option<&'a str> {
        match posted.origin() {
            "guild" => here,
            "external" => self.found.get(&posted.key)?.source_guild_name.as_deref(),
            _ => None,
        }
    }

    pub fn emojis<'a>(&'a self, list: &'a [Posted], here: Option<&'a str>) -> Vec<ShownEmoji<'a>> {
        list.iter()
            .map(|posted| {
                let id = posted.key.as_str();
                let origin = posted.origin();
                let is_plain = origin == "unicode";
                let known = self.found.get(id).map(|asset| asset.animated);
                let animated = known
                    .or_else(|| self.own.get(id).map(|own| own.animated))
                    .unwrap_or(false);
                let extension = if animated { "gif" } else { "webp" };
                ShownEmoji {
                    key: id,
                    origin,
                    count: posted.count,
                    name: self.name(id).filter(|_| !is_plain),
                    animated,
                    image_url: (!is_plain).then(|| {
                        format!("https://cdn.discordapp.com/emojis/{id}.{extension}?size=64")
                    }),
                    source_name: self.source(posted, here),
                }
            })
            .collect()
    }

    pub fn stickers<'a>(
        &'a self,
        list: &'a [Posted],
        here: Option<&'a str>,
    ) -> Vec<ShownSticker<'a>> {
        list.iter()
            .map(|posted| {
                let id = posted.key.as_str();
                ShownSticker {
                    key: id,
                    origin: posted.origin(),
                    count: posted.count,
                    name: self.name(id),
                    image_url: format!("https://media.discordapp.net/stickers/{id}.png?size=96"),
                    source_name: self.source(posted, here),
                }
            })
            .collect()
    }

    /// The servers the most come from.
    pub fn servers<'a>(&'a self, list: &'a [Posted]) -> Vec<ShownOrigin<'a>> {
        let mut servers: Vec<ShownOrigin> = Vec::new();
        // By identifier, else by name.
        let mut place_of: HashMap<Option<&str>, usize> = HashMap::new();
        for posted in list {
            let source = self
                .found
                .get(&posted.key)
                .filter(|asset| asset.status == "resolved");
            let guild_id = source.and_then(|asset| asset.source_guild_id.as_deref());
            let name = source.and_then(|asset| asset.source_guild_name.as_deref());
            let place = *place_of.entry(guild_id.or(name)).or_insert_with(|| {
                servers.push(ShownOrigin {
                    guild_id,
                    name,
                    count: 0,
                    items: 0,
                });
                servers.len() - 1
            });
            servers[place].count += posted.count;
            servers[place].items += 1;
        }
        servers.sort_by_key(|server| std::cmp::Reverse(server.count));
        servers.truncate(SERVERS_SHOWN);
        servers
    }
}
