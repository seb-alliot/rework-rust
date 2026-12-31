//! A transcript, read, and written in once it is a copy.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    PATH,
    bot_answers::{Detail, Meta, SharedLink},
    desk::{Desk, asked_transcript},
    entries::{Around, ShownEntries},
    server_names::ServerNames,
    show_part,
};
use base_web::response::Failure;
use base_writing::sent_values::Filled;
use dashboard_frame::visit::member_visit::Visit;
use tools::{
    discord::discord_conversation::ShownMessage,
    forms::{form_choices::Choice, htmx_forms::is_from_htmx},
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// The most messages shown at once.
const MOST_MESSAGES: usize = 400;

/// As `transcript_viewer` takes it.
#[derive(Default, Serialize)]
pub struct ShownTranscript {
    address: String,
    title: String,
    subtitle: String,
    may_write: bool,
    is_editable: bool,
    is_unread: bool,
    notes: String,
    gap: Option<String>,
    entries: Option<ShownEntries>,
    messages: Option<Vec<ShownMessage>>,
    deletion: String,
    copy: ShownCopy,
    share: ShownShare,
}

/// As `transcript_copy` takes it.
#[derive(Default, Serialize)]
struct ShownCopy {
    title: String,
    from: String,
    to: String,
    purged_before: Option<String>,
    gap: Option<String>,
    may_resync: bool,
}

/// As `transcript_share` takes it.
#[derive(Default, Serialize)]
pub struct ShownShare {
    pub address: String,
    pub link: Option<ShownLink>,
    pub channels: Vec<Choice>,
}

#[derive(Serialize)]
pub struct ShownLink {
    url: String,
    expiry: String,
}

/// As `transcript_edit` takes it.
#[derive(Serialize)]
pub struct EditPanel {
    pub address: String,
    pub title: String,
    pub notes: String,
}

/// `GET /logs/transcripts/{transcript_id}`: over the page that lists them.
pub async fn viewer(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(id) = asked_transcript(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&link_to(visit.guild_id(), PATH)).into_response());
    }
    let desk = Desk::open(&engine, &visit).await?;
    let transcript = ShownTranscript::ask(&desk, &id).await;
    Ok(show_part(request, "viewer", transcript))
}

pub fn path_of(id: &str) -> String {
    format!("/transcripts/{id}")
}

impl ShownTranscript {
    pub async fn ask(desk: &Desk<'_>, id: &str) -> Self {
        let path = path_of(id);
        let (detail, names) = tokio::join!(
            desk.visit.ask_bot_to_work::<Detail>(&path),
            ServerNames::ask(desk.guild_id()),
        );
        let shown = detail.and_then(|detail| Self::of(desk, &detail, names));
        shown.unwrap_or_else(|| Self {
            address: desk.address_of(id),
            is_unread: true,
            ..Self::default()
        })
    }

    /// `None` when its content can't be read.
    fn of(desk: &Desk<'_>, detail: &Detail, names: ServerNames) -> Option<Self> {
        let meta = &detail.meta;
        let is_editable = desk.may_write && meta.is_copy();
        // The messages of an original keep the look of Discord: only a copy is edited.
        let (entries, messages) = if meta.is_of_logs() || is_editable {
            (Some(shown_entries(desk, detail, &names)?), None)
        } else {
            let mut conversation = detail.conversation()?;
            conversation.messages.truncate(MOST_MESSAGES);
            (None, Some(conversation.shown(&desk.clock.zone)))
        };
        let title = meta.title.clone().unwrap_or_default();
        let named = if title.is_empty() {
            text("tl_untitled")
        } else {
            title.clone()
        };
        let address = desk.address_of(&meta.id);
        Some(Self {
            subtitle: subtitle(desk, meta),
            may_write: desk.may_write,
            is_editable,
            is_unread: false,
            notes: meta.notes.clone().unwrap_or_default(),
            gap: meta.gaps.first().map(|gap| purged(desk, &gap.before)),
            entries,
            messages,
            deletion: text_with("tl_delete_title", &[("title", &named)]),
            copy: ShownCopy::of(desk, meta, is_editable),
            share: ShownShare {
                address: address.clone(),
                link: meta.share.as_ref().map(|link| ShownLink::of(desk, link)),
                channels: names.channels,
            },
            title,
            address,
        })
    }
}

/// `None` when they can't be read.
pub fn shown_entries(
    desk: &Desk<'_>,
    detail: &Detail,
    names: &ServerNames,
) -> Option<ShownEntries> {
    let meta = &detail.meta;
    let around = Around {
        guild_id: desk.guild_id(),
        address: desk.address_of(&meta.id),
        is_editable: desk.may_write && meta.is_copy(),
        meta,
        roles: &names.roles,
        zone: &desk.clock.zone,
    };
    Some(ShownEntries::of(&detail.entries()?, &around))
}

fn subtitle(desk: &Desk<'_>, meta: &Meta) -> String {
    let (Some(start), Some(end)) = (&meta.start_time, &meta.end_time) else {
        return String::new();
    };
    text_with(
        "tl_viewer_sub",
        &[
            ("from", &desk.written(start)),
            ("to", &desk.written(end)),
            ("count", &meta.message_count.to_string()),
        ],
    )
}

fn purged(desk: &Desk<'_>, before: &DateTime<Utc>) -> String {
    text_with("tl_gap_banner", &[("date", &desk.written(before))])
}

impl ShownCopy {
    fn of(desk: &Desk<'_>, meta: &Meta, is_editable: bool) -> Self {
        let title = meta.title.filled();
        let last_gap = meta.gaps.iter().map(|gap| gap.before).max();
        let instant =
            |date: &Option<DateTime<Utc>>| date.map_or_else(String::new, |date| date.to_rfc3339());
        Self {
            title: title.map_or_else(String::new, |title| {
                text_with("tl_copy_title_default", &[("title", title)])
            }),
            from: instant(&meta.start_time),
            to: instant(&meta.end_time),
            purged_before: last_gap.map(|before| before.to_rfc3339()),
            gap: last_gap.map(|before| purged(desk, &before)),
            may_resync: is_editable && meta.is_of_logs(),
        }
    }
}

impl ShownLink {
    pub fn of(desk: &Desk<'_>, link: &SharedLink) -> Self {
        Self {
            url: link.url.clone(),
            expiry: link.expires_at.as_ref().map_or_else(
                || text("tl_share_never_expires"),
                |date| text_with("tl_share_expires_on", &[("date", &desk.written(date))]),
            ),
        }
    }
}
