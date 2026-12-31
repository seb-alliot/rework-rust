//! The ranking sites where the members vote.
use runique::prelude::Serialize;

use super::{Asked, Moves, moves_in};
use crate::saved::{VoteSite, VotesAnswer};
use guild_community_site::discussion::votes::providers::{self, Checked, PROVIDERS};
use tools::writing::translated_texts::{number, text, text_with};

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

#[derive(Serialize)]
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

fn shown(provider: &'static providers::Provider) -> Provider {
    let host = provider.host;
    Provider {
        key: provider.key,
        label: provider.label,
        host,
        cooldown_hours: i64::from(provider.cooldown_hours),
        checked: text(match provider.checked {
            Checked::Webhook => "ste_votes_verify_webhook",
            Checked::ByMember => "ste_votes_verify_user",
            Checked::ByAddress => "ste_votes_verify_ip",
        }),
        url_hint: text_with("ste_votes_url_hint", &[("host", host)]),
        key_label: if provider.key_name.is_empty() {
            String::new()
        } else {
            text_with("ste_votes_key", &[("name", provider.key_name)])
        },
    }
}

pub(super) fn votes(answer: Option<VotesAnswer>, asked: &Asked, here: &str) -> Votes {
    let is_missing = answer.is_none();
    let answer = answer.unwrap_or_default();
    let moves = moves_in(answer.vote_sites.iter().map(|site| site.id.as_str()));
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
            .into_iter()
            .zip(moves)
            .map(|(site, moves)| vote_row(site, moves, here))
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

fn vote_row(site: VoteSite, [up, down]: Moves, here: &str) -> VoteRow {
    let host = providers::Provider::of(&site.provider)
        .map_or(site.provider.as_str(), |provider| provider.host);
    let every = text_with(
        "ste_votes_cooldown",
        &[("hours", &site.cooldown_hours.to_string())],
    );
    let counted = text_with("ste_votes_count_30d", &[("count", &number(site.votes_30d))]);
    let webhook = match (site.webhook_url, site.webhook_secret) {
        (Some(url), Some(secret)) if !url.is_empty() && !secret.is_empty() => {
            Some(Webhook { url, secret })
        }
        _ => None,
    };
    VoteRow {
        said: format!("{host} · {every} · {counted}"),
        is_on: site.enabled,
        lacks_key: webhook.is_none() && !site.has_key,
        webhook,
        edit_href: format!("{here}?vote={}", runique::urlencoding::encode(&site.id)),
        up,
        down,
        delete_question: format!(
            "{}\n\n{}",
            text("ste_votes_delete_title"),
            text_with("ste_votes_delete_confirm", &[("label", &site.label)])
        ),
        id: site.id,
        label: site.label,
    }
}

/// The form for `edited`, or for a new vote site, which starts on the first
/// provider.
fn vote_form(edited: Option<&VoteSite>) -> Option<VoteForm> {
    let first = match edited {
        Some(site) => shown(providers::Provider::of(&site.provider)?),
        None => shown(&PROVIDERS[0]),
    };
    Some(VoteForm {
        title: text(if edited.is_some() {
            "ste_votes_edit"
        } else {
            "ste_votes_add"
        }),
        path: match edited {
            Some(site) => format!("/votes/{}/change", runique::urlencoding::encode(&site.id)),
            None => "/votes/add".to_string(),
        },
        is_new: edited.is_none(),
        providers: PROVIDERS.iter().map(shown).collect(),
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
