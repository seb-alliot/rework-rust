//! The members a reading keeps by what Discord says of them: a role, the server
//! tag they show, since when they are there.
use runique::chrono::{DateTime, Utc};

use super::periods::text_asked;
use crate::Asked;
use base_discord::{
    DiscordError,
    server_content::server::{self, Member},
};

/// The days on the server each tenure goes from and to.
const TENURES: [(&str, f64, f64); 4] = [
    ("7d", 0.0, 7.0),
    ("30d", 0.0, 30.0),
    ("6m", 30.0, 180.0),
    ("older", 180.0, f64::INFINITY),
];
/// The members without a tag.
const NO_TAG: &str = "none";
const LONGEST_TAG: usize = 8;
const MILLISECONDS_IN_A_DAY: f64 = 86_400_000.0;

pub(super) struct MemberGroup<'a> {
    role_id: Option<&'a str>,
    pub tag: Option<&'a str>,
    tenure: Option<&'static (&'static str, f64, f64)>,
}

impl<'a> MemberGroup<'a> {
    /// `None` when nothing of it is asked.
    pub fn asked(asked: &'a Asked, role_id: Option<&'a str>) -> Option<Self> {
        let tag = text_asked(asked, "tag")
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .filter(|tag| *tag == NO_TAG || tag.encode_utf16().count() <= LONGEST_TAG);
        let tenure = text_asked(asked, "tenure")
            .and_then(|asked| TENURES.iter().find(|(name, ..)| *name == asked));
        (role_id.is_some() || tag.is_some() || tenure.is_some()).then_some(Self {
            role_id,
            tag,
            tenure,
        })
    }

    pub fn tenure_name(&self) -> Option<&'static str> {
        self.tenure.map(|(name, ..)| *name)
    }

    /// Who is in it on the server. Without Discord's answer there is no telling:
    /// figures of everybody would pass for theirs.
    pub async fn member_ids(&self, guild_id: &str) -> Result<Vec<String>, DiscordError> {
        let members = server::all_members(guild_id).await?;
        let now = Utc::now();
        Ok(members
            .iter()
            .filter(|member| self.has(member, guild_id, now))
            .map(|member| member.id().to_string())
            .collect())
    }

    fn has(&self, member: &Member, guild_id: &str, now: DateTime<Utc>) -> bool {
        // Everybody has the role named as the server.
        let has_role = self
            .role_id
            .is_none_or(|role_id| role_id == guild_id || member.has_role(role_id));
        let shows_tag = self.tag.is_none_or(|wanted| {
            let shown = member.user.server_tag().map(|(_, tag, _)| tag);
            if wanted == NO_TAG {
                shown.is_none()
            } else {
                shown == Some(wanted)
            }
        });
        let is_there_since = self.tenure.is_none_or(|(_, least, most)| {
            days_there(member, now).is_some_and(|days| days >= *least && days < *most)
        });
        has_role && shows_tag && is_there_since
    }
}

fn days_there(member: &Member, now: DateTime<Utc>) -> Option<f64> {
    let since = DateTime::parse_from_rfc3339(member.joined_at.as_deref()?).ok()?;
    let spent = now.signed_duration_since(since).num_milliseconds();
    Some(spent as f64 / MILLISECONDS_IN_A_DAY)
}
