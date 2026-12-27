//! Who reads the transcripts, and what they may do of them.
use runique::{http::request::Request as Page, prelude::*};

use super::{MODULE, PATH};
use base_web::response::Failure;
use base_writing::format::iso_date;
use dashboard_frame::visit::member_visit::Visit;
use guild_core::features::sections::Sections;
use tools::{
    page::page_links::link_to,
    writing::{
        clock::{Clock, read_field},
        local_dates::{LocalDate, Written},
    },
};

/// The longest identifier the bot takes.
const LONGEST_ID: usize = 64;

pub struct Desk<'a> {
    pub visit: &'a Visit,
    pub clock: Clock,
    /// As the bot decides it for its writes.
    pub may_write: bool,
}

impl<'a> Desk<'a> {
    pub async fn open(engine: &AEngine, visit: &'a Visit) -> Result<Self, Failure> {
        let (zone, sections) = tokio::join!(
            visit.timezone(engine),
            Sections::of_any_module(&engine.db, &visit.member),
        );
        let rights = sections?.rights(MODULE);
        Ok(Self {
            visit,
            clock: Clock {
                zone: zone?,
                now: Utc::now(),
            },
            may_write: rights.can_moderate
                || rights.can_configure
                || visit.member.access.can_manage_settings(),
        })
    }

    pub fn guild_id(&self) -> &'a str {
        self.visit.guild_id()
    }

    pub fn address_of(&self, transcript_id: &str) -> String {
        address_of(self.guild_id(), transcript_id)
    }

    /// `date` as a sentence holds it.
    pub fn written(&self, date: &DateTime<Utc>) -> String {
        LocalDate::of(date, Written::Precise, &self.clock.zone).written()
    }

    /// The instant a field `datetime-local` holds, read in the `zone` of the browser, else
    /// in that of the server; `None` for one left empty.
    pub fn instant(&self, field: &str, zone: &str) -> Option<String> {
        let clock = self.clock.elsewhere(Some(zone));
        let written = read_field(field)?;
        Some(iso_date(&clock.instant(written).naive_utc()))
    }
}

pub fn address_of(guild_id: &str, transcript_id: &str) -> String {
    link_to(guild_id, &format!("{PATH}/{transcript_id}"))
}

/// The transcript the address names; `None` for what can't be one.
pub fn asked_transcript(request: &Page) -> Option<String> {
    let id = request.get_path("transcript_id")?;
    let is_safe = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-');
    let is_id = (1..=LONGEST_ID).contains(&id.len()) && id.bytes().all(is_safe);
    is_id.then(|| id.to_string())
}
