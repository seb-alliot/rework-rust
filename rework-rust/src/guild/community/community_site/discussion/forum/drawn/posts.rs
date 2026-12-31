//! The messages of a topic, a page at a time.
use runique::prelude::*;

use super::Drawing;
use crate::{
    content::site_html::{CHECK, DateStyle, FILE, avatar, empty, time_tag},
    discussion::forum::{PAGE_LENGTH, category, pages_of, topic},
};
use base_discord::server_content::server;
use base_discord_people::identities::{of_members, once_each};
use base_writing::{
    discord_html::{self, Mentioned},
    html::escaped,
};
use entities_websites::site_forum_post as post;

const PICTURE: u16 = 64;

/// The messages of `page`, and how many pages the topic has.
pub(in crate::discussion::forum) async fn drawn(
    drawing: &Drawing<'_>,
    category: &category::Model,
    topic: &topic::Model,
    page: u64,
) -> Result<(String, u64), DbErr> {
    let db = drawing.db;
    let of_topic = search!(post::Entity =>
        TopicId eq topic.id.as_str(), DeletedAt isnull, asc CreatedAt)
    .into_select();
    let count = of_topic.clone().count(db).await?;
    let pages = pages_of(count);
    let posts = of_topic
        .limit(PAGE_LENGTH)
        .offset((page - 1) * PAGE_LENGTH)
        .all(db)
        .await?;
    if posts.is_empty() {
        return Ok((empty(&drawing.text("no_posts")), pages));
    }

    let authors = once_each(posts.iter().map(|post| post.author_id.as_str()));
    let hidden = drawing.hidden_among(&authors).await?;
    let named = once_each(
        posts
            .iter()
            .flat_map(|post| discord_html::members_in(&post.content)),
    );
    let people = of_members(db, drawing.guild_id, &named, PICTURE).await?;
    // Discord out of reach leaves the usual word for a channel and a role.
    let server = server::server(drawing.guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let name_of = |kind: Mentioned, id: &str| match kind {
        Mentioned::Member => people.get(id).map(|known| known.name.clone()),
        Mentioned::Role => {
            let mut roles = server?.roles.iter();
            roles
                .find(|role| role.id == id)
                .map(|role| role.name.clone())
        }
        Mentioned::Channel => server?.channel(id).map(|channel| channel.name.clone()),
    };
    let opens_topic = |at: usize| page == 1 && at == 0;
    let lines: String = posts
        .iter()
        .enumerate()
        .map(|(at, post)| {
            let shown = Shown {
                text: discord_html::drawn(&post.content, name_of),
                is_hidden: hidden.contains(&post.author_id),
                opens_topic: opens_topic(at),
            };
            line(drawing, topic, post, &shown)
        })
        .collect();
    let pager = drawing.pager(&drawing.path_of(&category.slug, topic), page, count);
    let list = format!("<ol class=\"forum-posts\">{lines}</ol>{pager}");
    Ok((list, pages))
}

struct Shown {
    text: String,
    /// The author hid their profile.
    is_hidden: bool,
    opens_topic: bool,
}

fn line(drawing: &Drawing<'_>, topic: &topic::Model, post: &post::Model, shown: &Shown) -> String {
    let is_accepted = topic.accepted_post_id.as_deref() == Some(post.id.as_str());
    let (class, label) = if is_accepted {
        let label = format!("{} {}", CHECK.drawn(14), drawing.said("accepted", &[]));
        (
            "forum-post is-accepted",
            format!("<p class=\"forum-accepted-label\">{label}</p>"),
        )
    } else {
        ("forum-post", String::new())
    };
    let (picture, name) = if shown.is_hidden {
        let name = drawing.text("hidden_member");
        (
            avatar(None, &name),
            format!("<strong>{}</strong>", escaped(&name)),
        )
    } else {
        let name = format!(
            "<a href=\"/s/{}/u/{}\" rel=\"nofollow\"><strong>{}</strong></a>",
            escaped(drawing.site_slug),
            escaped(&post.author_id),
            escaped(&post.author_name)
        );
        (
            avatar(post.author_avatar.as_deref(), &post.author_name),
            name,
        )
    };
    let edited = post.edited_at.map_or_else(String::new, |_| {
        format!(" · {}", drawing.said("edited", &[]))
    });
    let files = post.attachments.as_array().map_or(0, Vec::len);
    let files = if files == 0 {
        String::new()
    } else {
        let said = drawing.said("attachments", &[("count", &files.to_string())]);
        format!("<p class=\"card-meta\">{} {said}</p>", FILE.drawn(14))
    };
    format!(
        "<li class=\"{class}\" id=\"p-{id}\">{picture}<div class=\"forum-post-body\">{label}\
         <p class=\"forum-post-head\">{name} <span class=\"card-meta\">{written}{edited}</span></p>\
         <div class=\"rich\">{text}</div>{files}\
         <p class=\"forum-post-actions\">{actions}</p></div></li>",
        id = escaped(&post.id),
        written = time_tag(&post.created_at, drawing.lang, DateStyle::Medium),
        text = shown.text,
        actions = actions(drawing, topic, post, is_accepted, shown.opens_topic),
    )
}

/// The link to the message on Discord, and the buttons the script shows to who
/// may use them. What opens the topic can't be its answer.
fn actions(
    drawing: &Drawing<'_>,
    topic: &topic::Model,
    post: &post::Model,
    is_accepted: bool,
    opens_topic: bool,
) -> String {
    let id = escaped(&post.id);
    let mut actions = String::new();
    if let (Some(thread), Some(message)) = (&topic.thread_id, &post.message_id) {
        actions.push_str(&format!(
            "<a class=\"card-meta\" href=\"https://discord.com/channels/{}/{}/{}\" target=\"_blank\" rel=\"noopener\">{}</a>",
            escaped(drawing.guild_id),
            escaped(thread),
            escaped(message),
            drawing.said("on_discord", &[])
        ));
    }
    if !opens_topic {
        let (accepted, key) = if is_accepted {
            (" data-accepted=\"1\"", "unaccept")
        } else {
            ("", "accept")
        };
        actions.push_str(&format!(
            "<button type=\"button\" class=\"btn btn-ghost btn-sm\" hidden data-forum-accept=\"{id}\" data-topic=\"{}\" data-topic-author=\"{}\"{accepted}>{}</button>",
            escaped(&topic.id),
            escaped(&topic.author_id),
            drawing.said(key, &[])
        ));
    }
    actions.push_str(&format!(
        "<button type=\"button\" class=\"btn btn-ghost btn-sm\" hidden data-forum-delete=\"{id}\" data-author=\"{}\">{}</button>",
        escaped(&post.author_id),
        drawing.said("delete", &[])
    ));
    actions
}
