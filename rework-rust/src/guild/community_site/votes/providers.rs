//! The ranking sites Kotbo knows, and how it finds the server in the address of a vote.
// Shared: packages/shared/src/site/votes.ts, `SITE_VOTE_PROVIDERS`.
use reqwest::Url;

/// How Kotbo knows that someone voted.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    /// The ranking site calls Kotbo at each vote.
    Webhook,
    /// Kotbo asks whether this member voted.
    ByMember,
    /// Kotbo asks whether the address of the visitor voted.
    ByAddress,
}

pub struct Provider {
    pub key: &'static str,
    pub label: &'static str,
    pub checked: Checked,
    /// Between two votes, when the server says nothing else.
    pub cooldown_hours: i32,
    /// The name the ranking site gives its key; empty without one.
    pub key_name: &'static str,
    pub host: &'static str,
}

pub static PROVIDERS: [Provider; 9] = [
    Provider {
        key: "topgg",
        label: "top.gg",
        checked: Checked::Webhook,
        cooldown_hours: 12,
        key_name: "",
        host: "top.gg",
    },
    Provider {
        key: "discordtop",
        label: "DiscordTop",
        checked: Checked::ByMember,
        cooldown_hours: 24,
        key_name: "api_key",
        host: "discordtop.net",
    },
    Provider {
        key: "topserveurs",
        label: "Top-Serveurs",
        checked: Checked::ByAddress,
        cooldown_hours: 2,
        key_name: "token",
        host: "top-serveurs.net",
    },
    Provider {
        key: "topgames",
        label: "Top-Games",
        checked: Checked::ByAddress,
        cooldown_hours: 2,
        key_name: "token",
        host: "top-games.net",
    },
    Provider {
        key: "serveurprive",
        label: "Serveur Privé",
        checked: Checked::ByAddress,
        cooldown_hours: 2,
        key_name: "api_key",
        host: "serveur-prive.net",
    },
    Provider {
        key: "serveursminecraft",
        label: "Serveurs-Minecraft.org",
        checked: Checked::ByAddress,
        cooldown_hours: 24,
        key_name: "server_id",
        host: "serveurs-minecraft.org",
    },
    Provider {
        key: "listeserveurs",
        label: "Liste-Serveurs.fr",
        checked: Checked::ByAddress,
        cooldown_hours: 3,
        key_name: "server_id",
        host: "liste-serveurs.fr",
    },
    Provider {
        key: "serveurliste",
        label: "ServeurListe",
        checked: Checked::ByAddress,
        cooldown_hours: 3,
        key_name: "api_key",
        host: "serveurliste.com",
    },
    Provider {
        key: "serveurminecraftvote",
        label: "Serveur-Minecraft-Vote.fr",
        checked: Checked::ByAddress,
        cooldown_hours: 3,
        key_name: "server_id",
        host: "serveur-minecraft-vote.fr",
    },
];

impl Provider {
    pub fn of(key: &str) -> Option<&'static Self> {
        PROVIDERS.iter().find(|provider| provider.key == key)
    }

    /// An address of the ranking site, or of a site under its name.
    pub(super) fn address(&self, sent: &str) -> Option<Url> {
        let address = Url::parse(sent.trim()).ok()?;
        let host = address.host_str()?;
        let is_its_own = host
            .strip_suffix(self.host)
            .is_some_and(|before| before.is_empty() || before.ends_with('.'));
        (address.scheme() == "https" && is_its_own).then_some(address)
    }

    /// The number of the server, for the ranking sites that write it in the address.
    pub(super) fn server_in(&self, address: &Url) -> Option<String> {
        let mut path = address.path_segments()?;
        let written = match self.key {
            "serveursminecraft" if address.path() == "/vote.php" => {
                let mut query = address.query_pairs();
                query.find(|(name, _)| name == "id")?.1.into_owned()
            }
            // `/name-of-the-server.123`
            "listeserveurs" => path.next()?.split_once('.')?.1.to_string(),
            // `/serveurs/name-of-the-server.123`
            "serveurminecraftvote" if matches!(path.next(), Some("serveur" | "serveurs")) => {
                let server = path.next()?;
                let number = server.rsplit_once('.').map_or(server, |(_, number)| number);
                number
                    .trim_start_matches(|letter: char| !letter.is_ascii_digit())
                    .to_string()
            }
            _ => return None,
        };
        let digits = written.bytes().take_while(u8::is_ascii_digit).count();
        (digits > 0).then(|| written[..digits].to_string())
    }
}
