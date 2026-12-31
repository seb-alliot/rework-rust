//! What the server already has of the plan: made by Kotbo, or with the same name.
use runique::{
    prelude::{serde_json::Value, *},
    translation::Lang,
};

use crate::{
    known_ids::KnownIds,
    plan::{self, Item, Kind, PLAN},
};
use base_discord::server_content::server::{Channel, Server, kind};
use base_writing::{format::without_accents, languages::AVAILABLE};

#[derive(Clone, Serialize)]
pub struct Match {
    pub id: String,
    pub name: String,
    /// `ref` for one Kotbo knows, `name` for one whose name looks like it: the page
    /// only suggests that one.
    pub source: &'static str,
}

impl Match {
    fn named(id: &str, name: &str) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            source: "name",
        }
    }

    pub fn is_sure(&self) -> bool {
        self.source == "ref"
    }
}

/// The channels Discord makes with every new server, under the names it gives them in
/// the languages it speaks: they are taken as they are, not made twice.
const OF_DISCORD: [(&str, Kind, &[&str]); 4] = [
    (
        "text.category",
        Kind::Category,
        &[
            "Text Channels",
            "Salons textuels",
            "Canales de texto",
            "Textkanäle",
            "Canais de Texto",
            "Canali testuali",
            "Tekstkanalen",
            "Kanały tekstowe",
        ],
    ),
    (
        "voice.category",
        Kind::Category,
        &[
            "Voice Channels",
            "Salons vocaux",
            "Canales de voz",
            "Sprachkanäle",
            "Canais de Voz",
            "Canali vocali",
            "Spraakkanalen",
            "Kanały głosowe",
        ],
    ),
    ("text.general", Kind::Text, GENERAL),
    ("voice.general", Kind::Voice, GENERAL),
];

const GENERAL: &[&str] = &[
    "general",
    "général",
    "allgemein",
    "geral",
    "generale",
    "algemeen",
    "ogólny",
];

/// Only the letters and digits: « 📜・Règlement » is « reglement ».
fn plain(name: &str) -> String {
    without_accents(name)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// What a channel is for the plan, `None` when it has nothing like it.
pub fn kind_of(channel: &Channel) -> Option<Kind> {
    match channel.kind {
        kind::CATEGORY => Some(Kind::Category),
        kind::VOICE => Some(Kind::Voice),
        kind::TEXT | kind::ANNOUNCEMENT | kind::STAGE => Some(Kind::Text),
        _ => None,
    }
}

/// What `id` is on the server: everyone's role is nothing to take.
pub fn kind_of_id(server: &Server, id: &str) -> Option<Kind> {
    if id != server.id() && server.roles.iter().any(|role| role.id == id) {
        return Some(Kind::Role);
    }
    server.channel(id).and_then(kind_of)
}

/// By the key of the plan. Two channels of the same name: the first one counts.
/// A server laid out before it changed its language kept the names of the former one:
/// they are looked for after those of `lang`.
pub fn existing(server: &Server, lang: Lang, known: &KnownIds) -> HashMap<&'static str, Match> {
    PLAN.iter()
        .filter(|item| item.kind != Kind::Module)
        .filter_map(|item| {
            let sure = known
                .get(item.key)
                .and_then(|id| sure_match(server, item, id));
            let found = sure.or_else(|| {
                std::iter::once(lang)
                    .chain(AVAILABLE.into_iter().map(Lang::from))
                    .find_map(|lang| match_by_name(server, item, &plain(&item.name(lang))))
            });
            Some((item.key, found?))
        })
        .collect()
}

fn sure_match(server: &Server, item: &Item, id: &str) -> Option<Match> {
    let name = if item.kind == Kind::Role {
        &server.roles.iter().find(|role| role.id == id)?.name
    } else {
        &server.channel(id)?.name
    };
    Some(Match {
        source: "ref",
        ..Match::named(id, name)
    })
}

fn match_by_name(server: &Server, item: &Item, wanted: &str) -> Option<Match> {
    if item.kind == Kind::Role {
        let mut roles = server.roles.iter().filter(|role| !server.is_everyone(role));
        let role = roles.find(|role| plain(&role.name) == wanted)?;
        return Some(Match::named(&role.id, &role.name));
    }
    let mut channels = server.channels.iter();
    let channel = channels
        .find(|channel| kind_of(channel) == Some(item.kind) && plain(&channel.name) == wanted)?;
    Some(Match::named(&channel.id, &channel.name))
}

/// Those Discord made itself. One where somebody wrote is the main channel of a
/// community: what to do of it is for the staff to say.
pub fn made_by_discord(
    server: &Server,
    known: &HashMap<&'static str, Match>,
) -> HashMap<&'static str, Match> {
    let mut found = HashMap::new();
    for channel in &server.channels {
        let Some(kind) = kind_of(channel) else {
            continue;
        };
        if kind == Kind::Text && channel.last_message_id.is_some() {
            continue;
        }
        let name = plain(&channel.name);
        let usual = OF_DISCORD
            .iter()
            .find(|(_, of, names)| *of == kind && names.iter().any(|usual| plain(usual) == name));
        let Some((key, ..)) = usual else { continue };
        let is_another = known
            .get(key)
            .is_some_and(|known| known.is_sure() && known.id != channel.id);
        if !is_another {
            found
                .entry(*key)
                .or_insert_with(|| Match::named(&channel.id, &channel.name));
        }
    }
    found
}

/// What the staff pointed out as already there, by the key of the plan, then the names of
/// what can't be taken: gone, or of another kind.
pub fn pointed_out(sent: &Value, server: &Server, lang: Lang) -> (KnownIds, Vec<String>) {
    let mut taken = KnownIds::new();
    let mut refused = Vec::new();
    for (key, id) in sent.as_object().into_iter().flatten() {
        let looks_right = |id: &&str| {
            (5..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
        };
        let Some(id) = id.as_str().filter(looks_right) else {
            continue;
        };
        let Some(item) = plan::find(key).filter(|item| item.kind != Kind::Module) else {
            continue;
        };
        if kind_of_id(server, id) == Some(item.kind) {
            taken.insert(key.clone(), id.to_string());
        } else {
            refused.push(item.name(lang));
        }
    }
    (taken, refused)
}
