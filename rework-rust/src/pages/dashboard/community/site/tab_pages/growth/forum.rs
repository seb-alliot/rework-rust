//! The forum of the site.
use runique::chrono_tz::Tz;
use runique::prelude::Serialize;

use super::forum_category_form::{CategoryForm, category_form};
use super::{Asked, Moves, moves_in};
use crate::saved::{CatalogRole, ForumAnswer, ForumCategory, ForumChannel, ForumPost};
use base_writing::format::without_accents;
use tools::writing::translated_texts::{date_and_time, number, text, text_with};

/// A message of the forum is shown up to that many characters.
const EXCERPT: usize = 240;

/// The readable part of a topic's address is that long at most.
const LONGEST_TOPIC_SLUG: usize = 60;

#[derive(Serialize)]
pub(super) struct Forum {
    is_missing: bool,
    may_manage: bool,
    new_href: String,
    categories: Vec<CategoryRow>,
    posts: Vec<PostRow>,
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

pub(super) fn forum(
    answer: Option<ForumAnswer>,
    roles: Vec<CatalogRole>,
    asked: &Asked,
    may_manage: bool,
    here: &str,
    site_url: &str,
    zone: &Tz,
) -> Forum {
    let is_missing = answer.is_none();
    let answer = answer.unwrap_or_default();
    let categories = &answer.categories;
    let moves = moves_in(categories.iter().map(|category| category.id.as_str()));
    let form = asked.category.filter(|_| may_manage).and_then(|id| {
        let edited = answer.categories.iter().find(|category| category.id == id);
        if edited.is_none() && id != "new" {
            return None;
        }
        Some(category_form(edited, &answer, roles))
    });
    let channels = &answer.forum_channels;
    Forum {
        is_missing,
        may_manage,
        new_href: format!("{here}?forum=new"),
        categories: answer
            .categories
            .into_iter()
            .zip(moves)
            .map(|(category, moves)| CategoryRow {
                href: format!("{site_url}/forum/{}", category.slug),
                edit_href: format!(
                    "{here}?forum={}",
                    runique::urlencoding::encode(&category.id)
                ),
                ..category_row(category, moves, channels, zone)
            })
            .collect(),
        posts: answer
            .recent
            .into_iter()
            .map(|post| post_row(post, site_url, zone))
            .collect(),
        post_delete_question: format!(
            "{}\n\n{}",
            text("ste_forum_post_delete_title"),
            text("ste_forum_post_delete_confirm")
        ),
        form,
    }
}

/// A category, without its addresses.
fn category_row(
    category: ForumCategory,
    [up, down]: Moves,
    channels: &[ForumChannel],
    zone: &Tz,
) -> CategoryRow {
    let is_mirror = category.mode == "MIRROR";
    let mut chips = Vec::new();
    if is_mirror {
        let id = category.channel_id.as_deref().unwrap_or_default();
        let known = channels.iter().find(|channel| channel.id == id);
        let channel = known.map_or(id, |channel| &channel.name);
        chips.push(text_with("ste_forum_mirror_of", &[("channel", channel)]));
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
        href: String::new(),
        chips,
        said,
        is_mirror,
        edit_href: String::new(),
        up,
        down,
        delete_question: format!(
            "{}\n\n{}",
            text("ste_forum_delete_title"),
            text_with(lost, &[("name", &category.name)])
        ),
        id: category.id,
        name: category.name,
    }
}

fn post_row(post: ForumPost, site_url: &str, zone: &Tz) -> PostRow {
    let topic = post.topic;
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
        id: post.id,
        topic_id: topic.id,
        title: topic.title,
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
