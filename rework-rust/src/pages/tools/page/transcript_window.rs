//! The address of the window that makes a transcript of the logs, with what a page
//! proposes in it. `transcript_button` of `components/transcripts/creation.html` opens it.
use base_writing::format::iso_date;
use runique::prelude::*;

use super::page_links::{link_to, query_of};

const PATH: &str = "/logs/transcripts/new";

#[derive(Default)]
pub struct Proposed<'a> {
    /// The last 24 hours without it.
    pub period: Option<(DateTime<Utc>, DateTime<Utc>)>,
    pub channel_id: Option<&'a str>,
    /// The id and the name of a member.
    pub member: Option<(&'a str, &'a str)>,
}

impl Proposed<'_> {
    /// `span` before `at`, and as long after.
    pub fn around(at: DateTime<Utc>, span: Duration) -> Self {
        Self {
            period: Some((at - span, at + span)),
            ..Self::default()
        }
    }

    pub fn address(&self, guild_id: &str) -> String {
        let written = |at: DateTime<Utc>| iso_date(&at.naive_utc());
        let (from, to) = self
            .period
            .map(|(from, to)| (written(from), written(to)))
            .unwrap_or_default();
        let (member_id, member_name) = self.member.unwrap_or_default();
        let query = query_of(&[
            ("from", &from),
            ("to", &to),
            ("channelId", self.channel_id.unwrap_or_default()),
            ("memberId", member_id),
            ("memberName", member_name),
        ]);
        format!("{}{query}", link_to(guild_id, PATH))
    }
}
