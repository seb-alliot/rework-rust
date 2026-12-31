//! The categories of the forum.
use runique::prelude::*;

use super::Drawing;
use crate::{
    content::site_html::{DateStyle, FORUM, MESSAGE, counted, empty, time_tag},
    discussion::forum::{category, counts_of},
};
use base_writing::html::escaped;
use entities_websites::site_forum_category::SiteForumMode;

pub(in crate::discussion::forum) async fn drawn(drawing: &Drawing<'_>) -> Result<String, DbErr> {
    let categories = search!(category::Entity =>
        SiteId eq drawing.site_id, asc SortOrder, asc CreatedAt)
    .all(drawing.db)
    .await?;
    let ids: Vec<&str> = categories.iter().map(|row| row.id.as_str()).collect();
    let counts = counts_of(drawing.db, &ids).await?;
    let list = if categories.is_empty() {
        empty(&drawing.text("empty"))
    } else {
        let lines: String = categories
            .iter()
            .map(|category| {
                let (count, last) = counts.get(&category.id).copied().unwrap_or_default();
                line(drawing, category, count, last)
            })
            .collect();
        format!("<ul class=\"forum-cats\">{lines}</ul>")
    };
    Ok(format!(
        "<div data-forum-live=\"index\" data-forum-kind=\"index\">{list}</div>"
    ))
}

fn line(
    drawing: &Drawing<'_>,
    category: &category::Model,
    topics: i64,
    last_post_at: Option<NaiveDateTime>,
) -> String {
    let is_mirror = category.mode == SiteForumMode::Mirror;
    let icon = if is_mirror { MESSAGE } else { FORUM }.drawn(20);
    let described = if category.description.is_empty() {
        String::new()
    } else {
        let description = escaped(&category.description);
        format!("<span class=\"forum-cat-desc\">{description}</span>")
    };
    let topics = drawing.said("topics_count", &[("count", &counted(topics, drawing.lang))]);
    let last = last_post_at.map_or_else(String::new, |at| {
        let at = time_tag(&at, drawing.lang, DateStyle::Medium);
        format!("<span class=\"card-meta\">{at}</span>")
    });
    let synced = if is_mirror {
        format!("<span class=\"tag\">{}</span>", drawing.said("synced", &[]))
    } else {
        String::new()
    };
    format!(
        "<li><a class=\"forum-cat\" href=\"/s/{}/forum/{}\">\
         <span class=\"forum-cat-icon\">{icon}</span>\
         <span class=\"forum-cat-main\"><strong>{}</strong>{described}</span>\
         <span class=\"forum-cat-stats\"><span>{topics}</span>{last}{synced}</span></a></li>",
        escaped(drawing.site_slug),
        escaped(&category.slug),
        escaped(&category.name),
    )
}
