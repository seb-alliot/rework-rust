//! The topics of a category, a page at a time.
use runique::prelude::*;

use super::Drawing;
use crate::{
    forum::{PAGE_LENGTH, category, topic},
    site_html::{DateStyle, LOCK, STAR, counted, empty, time_tag},
};
use base_discord_people::identities::{of_members, once_each};
use base_writing::html::escaped;

const PICTURE: u16 = 64;

pub(in crate::forum) async fn drawn(
    drawing: &Drawing<'_>,
    category: &category::Model,
    page: u64,
) -> Result<String, DbErr> {
    let (db, guild_id) = (drawing.db, drawing.guild_id);
    let of_category = search!(topic::Entity =>
        CategoryId eq category.id.as_str(), DeletedAt isnull, desc Pinned, desc LastPostAt)
    .into_select();
    let count = of_category.clone().count(db).await?;
    let topics = of_category
        .limit(PAGE_LENGTH)
        .offset((page - 1) * PAGE_LENGTH)
        .all(db)
        .await?;
    if topics.is_empty() {
        return Ok(empty(&drawing.text("no_topics")));
    }

    let ids = once_each(topics.iter().flat_map(|topic| {
        let last = topic.last_post_by.as_deref().filter(|id| !id.is_empty());
        [Some(topic.author_id.as_str()), last].into_iter().flatten()
    }));
    let people = of_members(db, guild_id, &ids, PICTURE).await?;
    let hidden = drawing.hidden_among(&ids).await?;
    let (hidden_name, someone) = (drawing.text("hidden_member"), drawing.text("someone"));
    let name_of = |id: &str| -> String {
        if hidden.contains(id) {
            return hidden_name.clone();
        }
        people
            .get(id)
            .map_or_else(|| someone.clone(), |known| known.name.clone())
    };
    let lines: String = topics
        .iter()
        .map(|topic| line(drawing, category, topic, &name_of))
        .collect();
    let base = format!("/s/{}/forum/{}", drawing.site_slug, category.slug);
    let pager = drawing.pager(&base, page, count);
    Ok(format!("<ul class=\"forum-topics\">{lines}</ul>{pager}"))
}

fn line(
    drawing: &Drawing<'_>,
    category: &category::Model,
    topic: &topic::Model,
    name_of: &impl Fn(&str) -> String,
) -> String {
    let mut classes = "forum-topic".to_string();
    let mut icons = String::new();
    if topic.pinned {
        classes.push_str(" is-pinned");
        icons.push_str(&format!("{} ", STAR.drawn(14)));
    }
    if topic.locked {
        classes.push_str(" is-locked");
        icons.push_str(&format!("{} ", LOCK.drawn(14)));
    }
    let mut solved = String::new();
    if topic.solved {
        classes.push_str(" is-solved");
        solved = format!("{} ", drawing.solved_pill());
    }
    let last_by = topic.last_post_by.as_deref().filter(|id| !id.is_empty());
    let last_by = last_by.map_or_else(String::new, |id| format!("<br>{}", escaped(&name_of(id))));
    let answers = counted(i64::from(topic.reply_count), drawing.lang);
    format!(
        "<li class=\"{classes}\"><div class=\"forum-topic-main\">\
         <a class=\"forum-topic-title\" href=\"{}\">{icons}{}</a>\
         <span class=\"card-meta\">{solved}{} · {}</span></div>\
         <span class=\"forum-topic-count\">{}</span>\
         <span class=\"forum-topic-last card-meta\">{}{last_by}</span></li>",
        escaped(&drawing.path_of(&category.slug, topic)),
        escaped(&topic.title),
        drawing.said("by", &[("name", &name_of(&topic.author_id))]),
        time_tag(&topic.created_at, drawing.lang, DateStyle::Medium),
        drawing.said("replies", &[("count", &answers)]),
        time_tag(&topic.last_post_at, drawing.lang, DateStyle::Short),
    )
}
