//! `/api/site/{site_id}/pages/{page_id}/comments`: the comments under an
//! article, and the one a member writes. What looks like a scam or an insult
//! waits for the staff.
use runique::{prelude::*, translation::Lang};

use crate::{
    audience::{
        activity::reward_participation,
        visitors::{SentBody, Viewer, Visit, may_read},
    },
    content::site_html::{DateStyle, avatar, empty, said, time_tag},
};
use base_bot::told::after_write::tell_site;
use base_database::{data_server::data_server, db::short_id};
use base_scheduling::background::run_in_background;
use base_settings::SETTINGS;
use base_web::{limits::rate_limiter, response::Failure};
use base_writing::{format::is_row_id, html::escaped, sent_values::cut_text};
use entities_websites::{
    site_comment::{self as comment, SiteCommentStatus},
    site_member_settings as settings,
    site_page::{self as page, SitePageKind},
};
use guild_automod::member_texts::verdict;
use guild_core::language::spoken_on;
use member_notifications::{
    kinds::{SITE_ACTIVITY, Severity},
    sending::{Notice, send},
};

const MOST_SHOWN: u64 = 200;
const LONGEST: usize = 2_000;
const SHORTEST: usize = 2;

/// For each member, in ten minutes.
static WRITTEN: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(5, 600));

#[derive(Deserialize)]
pub struct PageInPath {
    page_id: String,
}

#[derive(Serialize)]
struct ShownComments {
    html: String,
}

#[derive(Serialize)]
struct Written {
    ok: bool,
    id: String,
    status: &'static str,
}

impl Visit {
    /// The article `id`, when it is published.
    async fn article(&self, id: &str) -> Result<Option<page::Model>, DbErr> {
        if !is_row_id(id) {
            return Ok(None);
        }
        search!(page::Entity =>
            Id eq id,
            SiteId eq self.site.id.as_str(),
            Kind eq SitePageKind::Blog,
            PublishedAt not_null,
            ArchivedAt isnull)
        .first(self.db())
        .await
    }
}

/// `GET …/comments`: as the page draws them, with the form.
pub async fn read(
    visit: Visit,
    Path(PageInPath { page_id }): Path<PageInPath>,
) -> Result<Response, Failure> {
    let page = visit.article(&page_id).await?;
    let page = page.ok_or_else(|| visit.not_found())?;
    let viewer = visit.viewer().await?;
    if !may_read(&page, viewer.as_ref()) {
        let why = visit.lang.get("api.forbidden");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    let html = drawn(visit.db(), &page, visit.lang).await?;
    Ok(Json(ShownComments { html }).into_response())
}

async fn drawn(db: &ADb, page: &page::Model, lang: Lang) -> Result<String, DbErr> {
    let comments = search!(comment::Entity =>
        PageId eq page.id.as_str(), Status eq SiteCommentStatus::Visible, asc CreatedAt)
    .limit(MOST_SHOWN)
    .all(db)
    .await?;
    let list = if comments.is_empty() {
        empty(&lang.get("bot.site_comments_empty"))
    } else {
        let lines: String = comments.iter().map(|comment| line(comment, lang)).collect();
        format!("<ul class=\"comment-list\">{lines}</ul>")
    };
    let form = if page.comments_enabled {
        form(&page.id, lang)
    } else {
        String::new()
    };
    Ok(format!(
        "<section class=\"comments\" data-comments=\"{}\"><h2>{}</h2>{list}{form}</section>",
        escaped(&page.id),
        said(lang, "site_comments", &[])
    ))
}

fn line(comment: &comment::Model, lang: Lang) -> String {
    let first_letter = comment.author_name.chars().next().map(String::from);
    let picture = avatar(
        comment.author_avatar.as_deref(),
        first_letter.as_deref().unwrap_or_default(),
    );
    format!(
        "<li class=\"comment\" id=\"c-{}\">{picture}<div>\
         <p class=\"card-meta\"><strong>{}</strong> · {}</p>\
         <p class=\"rich\">{}</p></div></li>",
        escaped(&comment.id),
        escaped(&comment.author_name),
        time_tag(&comment.created_at, lang, DateStyle::Medium),
        escaped(&comment.content)
    )
}

fn form(page_id: &str, lang: Lang) -> String {
    let id = escaped(page_id);
    let placeholder = said(lang, "site_comment_placeholder", &[]);
    format!(
        "<form class=\"site-form\" data-comment=\"{id}\" data-requires-login=\"1\" novalidate>\
         <p class=\"form-auth\" data-login-hint>{login}</p>\
         <label class=\"sr-only\" for=\"comment-{id}\">{placeholder}</label>\
         <textarea id=\"comment-{id}\" name=\"content\" rows=\"3\" maxlength=\"{LONGEST}\" required placeholder=\"{placeholder}\"></textarea>\
         <p class=\"form-status\" role=\"status\" aria-live=\"polite\"></p>\
         <div class=\"form-actions\"><button type=\"submit\" class=\"btn btn-primary btn-sm\">{send}</button></div>\
         </form>",
        login = said(lang, "site_comment_login", &[]),
        send = said(lang, "site_comment_send", &[]),
    )
}

/// `POST …/comments`: `{ content }`.
pub async fn add(
    visit: Visit,
    Path(PageInPath { page_id }): Path<PageInPath>,
    SentBody(sent): SentBody,
) -> Result<Response, Failure> {
    let viewer = visit.member().await?;
    let page = visit.article(&page_id).await?;
    let page = page.filter(|page| may_read(page, Some(&viewer)));
    let page = page.ok_or_else(|| visit.not_found())?;
    if !page.comments_enabled {
        return Err(visit.refused(StatusCode::FORBIDDEN, "site_err_comments_closed"));
    }
    visit.slow_down(&WRITTEN, &viewer.user_id)?;
    let content = cut_text(sent["content"].as_str().unwrap_or_default().trim(), LONGEST);
    if content.encode_utf16().count() < SHORTEST {
        return Err(visit.refused(StatusCode::BAD_REQUEST, "site_err_invalid"));
    }

    let (db, guild_id) = (visit.db(), visit.site.guild_id.as_str());
    let held_for = verdict(db, guild_id, content).await?;
    let status = match held_for {
        Some(_) => SiteCommentStatus::Pending,
        None => SiteCommentStatus::Visible,
    };
    let is_visible = held_for.is_none();
    let shown_status = status.db_value();
    let written = comment::ActiveModel {
        id: Set(short_id()),
        page_id: Set(page.id.clone()),
        guild_id: Set(data_server(db, guild_id).await),
        author_id: Set(viewer.user_id.clone()),
        author_name: Set(viewer.name.clone()),
        author_avatar: Set(viewer.avatar_url.clone()),
        content: Set(content.to_string()),
        status: Set(status),
        moderation_reason: Set(held_for),
        ..Default::default()
    }
    .insert(db)
    .await?;

    if is_visible {
        let earned = format!("comment:{}", written.id);
        reward_participation(&visit.engine, guild_id, &viewer.user_id, earned);
        tell_site(guild_id, format!("comments:{}", page.id));
        tell_author(&visit, page, viewer);
    }
    let answer = Written {
        ok: true,
        id: written.id,
        status: shown_status,
    };
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// Tells who wrote the article, unless they commented it themselves.
fn tell_author(visit: &Visit, page: page::Model, commenter: Viewer) {
    if page.author_id == commenter.user_id {
        return;
    }
    let engine = visit.engine.clone();
    let guild_id = visit.site.guild_id.clone();
    let link = format!(
        "{}/s/{}/blog/{}",
        SETTINGS.dashboard_url, visit.site.slug, page.slug
    );
    run_in_background("notification de commentaire", async move {
        let db = &engine.db;
        if !wants_comments(db, &guild_id, &page.author_id).await? {
            return Ok(());
        }
        let lang = spoken_on(db, &guild_id).await;
        let title = page.published_title.as_deref().unwrap_or(&page.title);
        let title = lang
            .get("bot.site_notify_comment_title")
            .replace("{title}", title);
        let message = lang
            .get("bot.site_notify_comment_body")
            .replace("{name}", &commenter.name);
        let notice = Notice {
            guild_id: &guild_id,
            user_id: &page.author_id,
            kind: &SITE_ACTIVITY,
            title: &title,
            message: &message,
            severity: Severity::Info,
            link: Some(&link),
            actor_id: None,
            data: None,
        };
        send(db, notice).await
    });
}

/// Whether the member still takes the messages about comments: they do until
/// they turn them off.
async fn wants_comments(db: &ADb, guild_id: &str, user_id: &str) -> Result<bool, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let chosen = search!(settings::Entity => GuildId eq data_id, UserId eq user_id)
        .first(db)
        .await?;
    Ok(chosen.is_none_or(|chosen| chosen.notifications["comments"].as_bool() != Some(false)))
}
