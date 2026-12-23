//! What makes the site grow, as `SiteVotes.svelte` and `SiteForum.svelte`: the
//! ranking sites where the members vote for the server and the best voters,
//! the categories of the forum and its last messages to moderate.
//!
//! A vote site or a category is edited in a dialog that opens with the page:
//! `?vote=new` or `?vote={id}`, `?forum=new` or `?forum={id}`.
use chrono_tz::Tz;
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;

use super::saved::{CatalogRole, ForumAnswer, ForumCategory, ForumPost, VoteSite, VotesAnswer};
use crate::common::format::without_accents;
use crate::pages::dashboard::shared::translated_texts::{date_and_time, number, text, text_with};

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

/// A message of the forum is shown up to that many characters.
const EXCERPT: usize = 240;
/// The readable part of a topic's address is that long at most.
const LONGEST_TOPIC_SLUG: usize = 60;

/// What `components/site/growth.html` shows.
#[derive(Serialize)]
pub struct Growth {
    /// None for who doesn't manage the site.
    votes: Option<Votes>,
    forum: Forum,
}

#[derive(Serialize)]
struct Votes {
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
    /// The body that moves it up or down, if it can.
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
    /// What the form writes: `POST …/votes` or `PATCH …/votes/{id}`.
    writes: String,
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

#[derive(Serialize)]
struct Forum {
    is_missing: bool,
    may_manage: bool,
    new_href: String,
    categories: Vec<CategoryRow>,
    posts: Vec<PostRow>,
    /// `{imported}` is read in the answer.
    imported: String,
    post_delete_question: String,
    form: Option<CategoryForm>,
}

#[derive(Serialize)]
struct CategoryRow {
    id: String,
    name: String,
    href: String,
    /// What says it mirrors a channel, and that only the staff opens topics.
    chips: Vec<String>,
    said: String,
    is_mirror: bool,
    edit_href: String,
    up: Option<String>,
    down: Option<String>,
    delete_question: String,
}

#[derive(Serialize)]
struct PostRow {
    id: String,
    topic_id: String,
    title: String,
    href: String,
    is_pinned: bool,
    is_locked: bool,
    said: String,
    excerpt: String,
}

/// The dialog that adds or edits a category of the forum.
#[derive(Serialize)]
struct CategoryForm {
    title: String,
    writes: String,
    is_new: bool,
    name: String,
    description: String,
    is_mirror: bool,
    channel_id: String,
    channels: Vec<ChannelChoice>,
    roles: Vec<RoleChoice>,
    /// The roles picked that the server no longer lists: sent back as they are.
    kept_role_ids: Vec<String>,
    staff_topics_only: bool,
}

#[derive(Serialize)]
struct ChannelChoice {
    id: String,
    label: String,
    is_closed: bool,
}

#[derive(Serialize)]
struct RoleChoice {
    id: String,
    name: String,
    /// Empty for the colour of the text.
    color: String,
    is_picked: bool,
}

/// What the address asks to edit: `new`, or the id of a vote site or of a
/// category.
pub struct Asked<'a> {
    /// The site's API, which the forms write to.
    pub api: &'a str,
    pub vote: Option<&'a str>,
    pub category: Option<&'a str>,
}

/// What the bot answered; `votes` is only asked for who manages the site.
pub struct Answers {
    pub votes: Option<VotesAnswer>,
    pub forum: Option<ForumAnswer>,
    pub roles: Vec<CatalogRole>,
}

/// The growth tab at the address `here`, for a site served at `site_url`.
pub fn growth(
    answers: Answers,
    asked: &Asked,
    may_manage: bool,
    here: &str,
    site_url: &str,
    zone: &Tz,
) -> Growth {
    Growth {
        votes: may_manage.then(|| votes(answers.votes, asked, here)),
        forum: forum(
            answers.forum,
            &answers.roles,
            asked,
            may_manage,
            here,
            site_url,
            zone,
        ),
    }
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

/// The body that puts the ids in the order where `index` took the place of
/// the one `delta` further.
fn moved(ids: &[&str], index: usize, forward: bool) -> Option<String> {
    let other = if forward {
        index + 1
    } else {
        index.checked_sub(1)?
    };
    if other >= ids.len() {
        return None;
    }
    let mut ordered = ids.to_vec();
    ordered.swap(index, other);
    Some(json!({ "ids": ordered }).to_string())
}

fn votes(answer: Option<VotesAnswer>, asked: &Asked, here: &str) -> Votes {
    let is_missing = answer.is_none();
    let answer = answer.unwrap_or_default();
    let ids: Vec<&str> = answer
        .vote_sites
        .iter()
        .map(|site| site.id.as_str())
        .collect();
    let form = asked.vote.and_then(|vote| {
        if vote == "new" {
            return vote_form(None, asked.api);
        }
        let edited = answer.vote_sites.iter().find(|site| site.id == vote)?;
        vote_form(Some(edited), asked.api)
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
fn vote_form(edited: Option<&VoteSite>, api: &str) -> Option<VoteForm> {
    let first = provider(edited.map_or(PROVIDERS[0].0, |site| site.provider.as_str()))?;
    Some(VoteForm {
        title: text(if edited.is_some() {
            "ste_votes_edit"
        } else {
            "ste_votes_add"
        }),
        writes: match edited {
            Some(site) => format!("PATCH {api}/votes/{}", urlencoding::encode(&site.id)),
            None => format!("POST {api}/votes"),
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

fn forum(
    answer: Option<ForumAnswer>,
    roles: &[CatalogRole],
    asked: &Asked,
    may_manage: bool,
    here: &str,
    site_url: &str,
    zone: &Tz,
) -> Forum {
    let is_missing = answer.is_none();
    let answer = answer.unwrap_or_default();
    let ids: Vec<&str> = answer
        .categories
        .iter()
        .map(|category| category.id.as_str())
        .collect();
    let form = asked.category.filter(|_| may_manage).and_then(|id| {
        let edited = answer.categories.iter().find(|category| category.id == id);
        if edited.is_none() && id != "new" {
            return None;
        }
        Some(category_form(edited, &answer, roles, asked.api))
    });
    let channel_name = |id: Option<&String>| {
        let id = id.map(String::as_str).unwrap_or_default();
        answer
            .forum_channels
            .iter()
            .find(|channel| channel.id == id)
            .map_or(id, |channel| channel.name.as_str())
            .to_string()
    };
    Forum {
        is_missing,
        may_manage,
        new_href: format!("{here}?forum=new"),
        categories: answer
            .categories
            .iter()
            .enumerate()
            .map(|(index, category)| {
                let is_mirror = category.mode == "MIRROR";
                let mut chips = Vec::new();
                if is_mirror {
                    let channel = channel_name(category.channel_id.as_ref());
                    chips.push(text_with("ste_forum_mirror_of", &[("channel", &channel)]));
                }
                if category.staff_topics_only {
                    chips.push(text("ste_forum_staff_topics"));
                }
                let mut said = text_with(
                    "ste_forum_topic_count",
                    &[("count", &number(category.topic_count))],
                );
                if let Some(last) = &category.last_post_at {
                    let last = text_with("ste_forum_last", &[("date", &date_and_time(last, zone))]);
                    said = format!("{said} · {last}");
                }
                let lost = if is_mirror {
                    "ste_forum_delete_mirror"
                } else {
                    "ste_forum_delete_confirm"
                };
                CategoryRow {
                    id: category.id.clone(),
                    name: category.name.clone(),
                    href: format!("{site_url}/forum/{}", category.slug),
                    chips,
                    said,
                    is_mirror,
                    edit_href: format!("{here}?forum={}", urlencoding::encode(&category.id)),
                    up: moved(&ids, index, false),
                    down: moved(&ids, index, true),
                    delete_question: format!(
                        "{}\n\n{}",
                        text("ste_forum_delete_title"),
                        text_with(lost, &[("name", &category.name)])
                    ),
                }
            })
            .collect(),
        posts: answer
            .recent
            .iter()
            .map(|post| post_row(post, site_url, zone))
            .collect(),
        imported: text_with("ste_forum_imported", &[("count", "{imported}")]),
        post_delete_question: format!(
            "{}\n\n{}",
            text("ste_forum_post_delete_title"),
            text("ste_forum_post_delete_confirm")
        ),
        form,
    }
}

fn post_row(post: &ForumPost, site_url: &str, zone: &Tz) -> PostRow {
    let topic = &post.topic;
    let source = if post.source == "discord" {
        "Discord".to_string()
    } else {
        text("ste_forum_from_site")
    };
    let date = post
        .created_at
        .map(|at| date_and_time(&at, zone))
        .unwrap_or_default();
    PostRow {
        id: post.id.clone(),
        topic_id: topic.id.clone(),
        title: topic.title.clone(),
        href: format!(
            "{site_url}/forum/{}/{}#p-{}",
            topic.category.slug,
            topic_segment(&topic.id, &topic.title),
            post.id
        ),
        is_pinned: topic.pinned,
        is_locked: topic.locked,
        said: format!(
            "{} · {} · {date} · {source}",
            post.author_name, topic.category.name
        ),
        excerpt: post.content.chars().take(EXCERPT).collect(),
    }
}

/// The last segment of a topic's address, as the bot's `forumTopicSegment`:
/// its id, then its title made readable.
fn topic_segment(id: &str, title: &str) -> String {
    let folded = without_accents(title);
    let mut slug = String::new();
    for character in folded.chars() {
        if character.is_ascii_lowercase() || character.is_ascii_digit() {
            slug.push(character);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.chars().take(LONGEST_TOPIC_SLUG).collect();
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        id.to_string()
    } else {
        format!("{id}-{slug}")
    }
}

fn category_form(
    edited: Option<&ForumCategory>,
    answer: &ForumAnswer,
    roles: &[CatalogRole],
    api: &str,
) -> CategoryForm {
    let no_permission = text("ste_forum_channel_no_perm");
    CategoryForm {
        title: text(if edited.is_some() {
            "ste_forum_edit"
        } else {
            "ste_forum_add"
        }),
        writes: match edited {
            Some(category) => format!(
                "PATCH {api}/forum/categories/{}",
                urlencoding::encode(&category.id)
            ),
            None => format!("POST {api}/forum/categories"),
        },
        is_new: edited.is_none(),
        name: edited
            .map(|category| category.name.clone())
            .unwrap_or_default(),
        description: edited
            .map(|category| category.description.clone())
            .unwrap_or_default(),
        is_mirror: edited.is_some_and(|category| category.mode == "MIRROR"),
        channel_id: edited
            .and_then(|category| category.channel_id.clone())
            .unwrap_or_default(),
        channels: answer
            .forum_channels
            .iter()
            .map(|channel| ChannelChoice {
                id: channel.id.clone(),
                label: if channel.bot_can_manage {
                    format!("#{}", channel.name)
                } else {
                    format!("#{} ({no_permission})", channel.name)
                },
                is_closed: !channel.bot_can_manage,
            })
            .collect(),
        roles: roles
            .iter()
            .map(|role| RoleChoice {
                id: role.id.clone(),
                name: role.name.clone(),
                color: if role.color == "#000000" {
                    String::new()
                } else {
                    role.color.clone()
                },
                is_picked: edited
                    .is_some_and(|category| category.write_role_ids.contains(&role.id)),
            })
            .collect(),
        kept_role_ids: edited
            .map(|category| {
                category
                    .write_role_ids
                    .iter()
                    .filter(|id| !roles.iter().any(|role| role.id == **id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default(),
        staff_topics_only: edited.is_some_and(|category| category.staff_topics_only),
    }
}
