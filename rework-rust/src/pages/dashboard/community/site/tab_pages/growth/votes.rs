//! The ranking sites where the members vote.
use runique::prelude::Serialize;

use super::{Asked, moved};
use crate::saved::{VoteSite, VotesAnswer};
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

/// The ranking sites Kotbo knows, as `packages/shared/src/site/votes.ts`: key,
/// label, how a vote is checked (`webhook`, `user` or `ip`), hours between two
/// votes, name of the key it gives if any, host.
const PROVIDERS: [(&str, &str, &str, i64, &str, &str); 9] = [
    ("topgg", "top.gg", "webhook", 12, "", "top.gg"),
    (
        "discordtop",
        "DiscordTop",
        "user",
        24,
        "api_key",
        "discordtop.net",
    ),
    (
        "topserveurs",
        "Top-Serveurs",
        "ip",
        2,
        "token",
        "top-serveurs.net",
    ),
    ("topgames", "Top-Games", "ip", 2, "token", "top-games.net"),
    (
        "serveurprive",
        "Serveur Privé",
        "ip",
        2,
        "api_key",
        "serveur-prive.net",
    ),
    (
        "serveursminecraft",
        "Serveurs-Minecraft.org",
        "ip",
        24,
        "server_id",
        "serveurs-minecraft.org",
    ),
    (
        "listeserveurs",
        "Liste-Serveurs.fr",
        "ip",
        3,
        "server_id",
        "liste-serveurs.fr",
    ),
    (
        "serveurliste",
        "ServeurListe",
        "ip",
        3,
        "api_key",
        "serveurliste.com",
    ),
    (
        "serveurminecraftvote",
        "Serveur-Minecraft-Vote.fr",
        "ip",
        3,
        "server_id",
        "serveur-minecraft-vote.fr",
    ),
];

#[derive(Serialize)]
pub(super) struct Votes {
    /// The bot didn't answer.
    is_missing: bool,
    new_href: String,
    sites: Vec<VoteRow>,
    voters: Vec<VoterRow>,
    regenerate_question: String,
    form: Option<VoteForm>,
}

#[derive(Serialize)]
struct VoteRow {
    id: String,
    label: String,
    /// Its host, the time between two votes and the votes of the last 30 days.
    said: String,
    is_on: bool,
    webhook: Option<Webhook>,
    lacks_key: bool,
    edit_href: String,
    /// The ids in their order once it went up or down, if it can.
    up: Option<String>,
    down: Option<String>,
    delete_question: String,
}

#[derive(Serialize)]
struct Webhook {
    url: String,
    secret: String,
}

#[derive(Serialize)]
struct VoterRow {
    rank: usize,
    name: String,
    initial: String,
    avatar_url: Option<String>,
    votes: String,
}

/// The dialog that adds or edits a vote site.
#[derive(Serialize)]
struct VoteForm {
    title: String,
    /// Where it is sent, after the address of the page.
    path: String,
    is_new: bool,
    providers: Vec<Provider>,
    /// The provider the form starts on.
    provider: Provider,
    label: String,
    vote_url: String,
    cooldown_hours: i64,
    key_hint: String,
}

#[derive(Serialize, Clone)]
struct Provider {
    key: &'static str,
    label: &'static str,
    host: &'static str,
    cooldown_hours: i64,
    /// How its votes are checked, said to the member.
    checked: String,
    url_hint: String,
    /// The label of its key; empty when it has none.
    key_label: String,
}

fn provider(key: &str) -> Option<Provider> {
    PROVIDERS.iter().find(|(each, ..)| *each == key).map(
        |(key, label, checked, cooldown_hours, key_name, host)| Provider {
            key,
            label,
            host,
            cooldown_hours: *cooldown_hours,
            checked: match *checked {
                "webhook" => text("ste_votes_verify_webhook"),
                "user" => text("ste_votes_verify_user"),
                _ => text("ste_votes_verify_ip"),
            },
            url_hint: text_with("ste_votes_url_hint", &[("host", *host)]),
            key_label: if key_name.is_empty() {
                String::new()
            } else {
                text_with("ste_votes_key", &[("name", *key_name)])
            },
        },
    )
}

pub(super) fn votes(answer: Option<VotesAnswer>, asked: &Asked, here: &str) -> Votes {
    let is_missing = answer.is_none();
    let answer = answer.unwrap_or_default();
    let ids: Vec<&str> = answer
        .vote_sites
        .iter()
        .map(|site| site.id.as_str())
        .collect();
    let form = asked.vote.and_then(|vote| {
        if vote == "new" {
            return vote_form(None);
        }
        let edited = answer.vote_sites.iter().find(|site| site.id == vote)?;
        vote_form(Some(edited))
    });
    Votes {
        is_missing,
        new_href: format!("{here}?vote=new"),
        sites: answer
            .vote_sites
            .iter()
            .enumerate()
            .map(|(index, site)| vote_row(site, &ids, index, here))
            .collect(),
        voters: answer
            .top_voters
            .into_iter()
            .enumerate()
            .map(|(index, voter)| VoterRow {
                rank: index + 1,
                initial: voter
                    .name
                    .chars()
                    .next()
                    .map(|first| first.to_uppercase().to_string())
                    .unwrap_or_default(),
                name: voter.name,
                avatar_url: voter.avatar_url,
                votes: text_with("ste_votes_count", &[("count", &number(voter.votes))]),
            })
            .collect(),
        regenerate_question: format!(
            "{}\n\n{}",
            text("ste_votes_regenerate_title"),
            text("ste_votes_regenerate_confirm")
        ),
        form,
    }
}

fn vote_row(site: &VoteSite, ids: &[&str], index: usize, here: &str) -> VoteRow {
    let host = provider(&site.provider).map_or(site.provider.as_str(), |provider| provider.host);
    let every = text_with(
        "ste_votes_cooldown",
        &[("hours", &site.cooldown_hours.to_string())],
    );
    let counted = text_with("ste_votes_count_30d", &[("count", &number(site.votes_30d))]);
    let webhook = match (&site.webhook_url, &site.webhook_secret) {
        (Some(url), Some(secret)) if !url.is_empty() && !secret.is_empty() => Some(Webhook {
            url: url.clone(),
            secret: secret.clone(),
        }),
        _ => None,
    };
    VoteRow {
        id: site.id.clone(),
        label: site.label.clone(),
        said: format!("{host} · {every} · {counted}"),
        is_on: site.enabled,
        lacks_key: webhook.is_none() && !site.has_key,
        webhook,
        edit_href: format!("{here}?vote={}", urlencoding::encode(&site.id)),
        up: moved(ids, index, false),
        down: moved(ids, index, true),
        delete_question: format!(
            "{}\n\n{}",
            text("ste_votes_delete_title"),
            text_with("ste_votes_delete_confirm", &[("label", &site.label)])
        ),
    }
}

/// The form for `edited`, or for a new vote site, which starts on the first
/// provider.
fn vote_form(edited: Option<&VoteSite>) -> Option<VoteForm> {
    let first = provider(edited.map_or(PROVIDERS[0].0, |site| site.provider.as_str()))?;
    Some(VoteForm {
        title: text(if edited.is_some() {
            "ste_votes_edit"
        } else {
            "ste_votes_add"
        }),
        path: match edited {
            Some(site) => format!("/votes/{}/change", urlencoding::encode(&site.id)),
            None => "/votes/add".to_string(),
        },
        is_new: edited.is_none(),
        providers: PROVIDERS
            .iter()
            .filter_map(|(key, ..)| provider(key))
            .collect(),
        label: edited.map(|site| site.label.clone()).unwrap_or_default(),
        vote_url: edited.map(|site| site.vote_url.clone()).unwrap_or_default(),
        cooldown_hours: edited.map_or(first.cooldown_hours, |site| site.cooldown_hours),
        key_hint: text(if edited.is_some_and(|site| site.has_key) {
            "ste_votes_key_keep"
        } else {
            "ste_votes_key_hint"
        }),
        provider: first,
    })
}
