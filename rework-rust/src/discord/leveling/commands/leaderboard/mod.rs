//! `/leaderboard`: the ten first members by their messages, their time in voice, both, or
//! their XP; in one picture or in a text, written again every hour where the staff asks
//! for it.
mod automatic;
mod scores;
mod text;

use runique::prelude::*;

use super::{refuse_outside_servers, shown_picture};
use base_bot::told::leveling::{DrawnCurve, DrawnMember, Leaderboard, leaderboard_picture};
use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::server::{self, Member},
};
use base_discord_people::identities::{IMAGES, usual_avatar};
use discord_shared::{
    calls::CommandCall,
    failures::Failed,
    language::{said, said_with},
    panels::{PRIMARY, SUCCESS},
};
use guild_progression::levels::{Curve, LevelSettings};
use scores::Score;

const USUAL_DAYS: i64 = 30;
const PINK: u32 = 0xeb459e;
const YELLOW: u32 = 0xfee75c;

/// What the members are ranked by.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Messages,
    Voice,
    /// Messages, and minutes in voice counted twice.
    Mixed,
    Xp,
}

impl Kind {
    fn asked(call: &CommandCall) -> Self {
        match call.text("type") {
            Some("messages") => Self::Messages,
            Some("voice") => Self::Voice,
            Some("xp") => Self::Xp,
            _ => Self::Mixed,
        }
    }

    /// As the command and the database name it.
    fn name(self) -> &'static str {
        match self {
            Self::Messages => "messages",
            Self::Voice => "voice",
            Self::Mixed => "mixed",
            Self::Xp => "xp",
        }
    }

    fn color(self) -> u32 {
        match self {
            Self::Messages => PRIMARY,
            Self::Voice => SUCCESS,
            Self::Mixed => YELLOW,
            Self::Xp => PINK,
        }
    }
}

/// One of the ten, once Discord told who they are.
struct Ranked {
    name: String,
    avatar_url: Option<String>,
    score: Score,
}

struct Asked<'a> {
    call: &'a CommandCall,
    guild_id: &'a str,
    kind: Kind,
    days: i64,
    is_text: bool,
}

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse_outside_servers(call, "c5_guild_only").await;
    };
    call.answer_later().await?;

    let asked = Asked {
        call,
        guild_id,
        kind: Kind::asked(call),
        days: call.integer("periode").unwrap_or(USUAL_DAYS),
        is_text: call.text("style") == Some("embed"),
    };
    let db = &call.engine.db;
    let curve = LevelSettings::read(db, guild_id).await?.curve;
    let scores = scores::ten_first(db, guild_id, asked.kind, asked.days, &curve).await?;
    let mut ranked = Vec::with_capacity(scores.len());
    for score in scores {
        ranked.push(asked.identified(score).await);
    }
    let shown = if asked.is_text {
        text::written(&asked, &ranked, &curve).await
    } else {
        asked.drawn(ranked, &curve).await?
    };
    let message_id = call.edit_answer_and_locate(&shown).await?;
    match call.boolean("auto_refresh") {
        Some(is_wanted) => automatic::change(&asked, is_wanted, message_id).await,
        None => Ok(()),
    }
}

impl Asked<'_> {
    /// With the name and the picture they have on Discord now; neither for who left.
    async fn identified(&self, score: Score) -> Ranked {
        let user_id = &score.user_id;
        let found = server::member(self.guild_id, user_id).await;
        let found = found.inspect_err(|error| {
            tracing::warn!(%error, guild_id = self.guild_id, user_id, "membre classé illisible");
        });
        let member = found.as_ref().ok().and_then(|found| (**found).as_ref());
        let unknown = || {
            let values = [("userId", user_id.as_str())];
            said_with(self.call.lang, "c5_leaderboard_unknown_user", &values)
        };
        Ranked {
            name: member.map_or_else(unknown, |member| member.shown_name().to_string()),
            avatar_url: member.map(picture_of),
            score,
        }
    }

    async fn drawn(&self, ranked: Vec<Ranked>, curve: &Curve) -> Result<Message, Failed> {
        let members = ranked.into_iter().map(|member| DrawnMember {
            name: member.name,
            score: member.score.score,
            avatar_url: member.avatar_url,
            level: member.score.level,
        });
        let asked = Leaderboard {
            guild_id: self.guild_id,
            members: members.collect(),
            kind: self.kind.name(),
            period_days: self.days,
            curve: DrawnCurve {
                base_xp: curve.base_xp,
                linear_xp: curve.linear_xp,
                exponent: curve.exponent,
                max_level: curve.max_level,
            },
            locale: self.call.lang.code(),
        };
        let picture = leaderboard_picture(&asked).await.map_err(|error| {
            tracing::error!(error, guild_id = self.guild_id, "classement non dessiné");
            Failed::Undelivered("classement non dessiné")
        })?;
        let parts = vec![self.footer()];
        let color = self.kind.color();
        Ok(shown_picture("leaderboard.png", picture, color, parts))
    }

    fn footer(&self) -> Component {
        let values = [("user", self.call.user.name.as_str())];
        let text = said_with(self.call.lang, "c5_leaderboard_footer", &values);
        Component::text(format!("-# {text}"))
    }

    fn label(&self) -> String {
        let name = format!("c5_leaderboard_type_{}", self.kind.name());
        said(self.call.lang, &name)
    }
}

/// The picture of the account, still: the bot draws it.
fn picture_of(member: &Member) -> String {
    let user_id = member.id();
    match member.user.avatar.as_deref() {
        Some(hash) => format!("{IMAGES}/avatars/{user_id}/{hash}.png?size=64"),
        None => usual_avatar(user_id),
    }
}
