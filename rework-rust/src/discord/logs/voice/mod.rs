//! Who enters a voice channel, leaves it or goes to another: told in the journals, and
//! counted for the member and for the staff. The minutes of the server and of its channels
//! are counted by the analytics.
mod attribution;
mod batches;

use runique::{chrono::TimeDelta, prelude::*, translation::Lang};
use twilight_model::gateway::event::Event;

use crate::{
    audit_feed::author_of,
    journal::{self, Entry, Who},
    members::{
        described,
        profiles::{self, Added, of_member},
        staff_activity,
    },
    messages::{case_button, lang_of},
};
use base_bot::told::voice_intents::{self, VoiceAct};
use base_discord::{requests::messages::Embed, server_content::server::Member};
use base_writing::format::iso_date;
use discord_shared::{
    failures::Failed,
    language::{said, said_with},
    module::Heard,
    places, voice_moves,
};
use guild_discord_logs::publishing;

const COLOUR: u32 = 0x45_7b9d;

/// What a member did, between two channels.
#[derive(Clone, Copy)]
enum Passage {
    In(u64),
    Out(u64),
    Between(u64, u64),
}

impl Passage {
    fn of(from: Option<u64>, to: Option<u64>) -> Option<Self> {
        match (from, to) {
            (None, Some(to)) => Some(Self::In(to)),
            (Some(from), None) => Some(Self::Out(from)),
            (Some(from), Some(to)) => Some(Self::Between(from, to)),
            (None, None) => None,
        }
    }

    fn kind(self) -> &'static str {
        match self {
            Self::In(_) => "voice_join",
            Self::Out(_) => "voice_leave",
            Self::Between(..) => "voice_move",
        }
    }
}

struct Told {
    guild: u64,
    user: u64,
    /// `None` for a member Discord didn't describe: they left the server.
    tag: Option<String>,
    passage: Passage,
    /// How long they were in the channel they left, when it is known.
    stayed: Option<TimeDelta>,
    at: NaiveDateTime,
}

pub async fn on_change(heard: &Heard) -> Result<(), Failed> {
    let Event::VoiceStateUpdate(state) = &heard.event else {
        return Ok(());
    };
    let (Some(guild_id), Some(guild)) = (&heard.guild_id, heard.event.guild_id()) else {
        return Ok(());
    };
    let before = heard.voice_before.as_deref();
    // A microphone cut, say.
    let Some(seen) = voice_moves::told_by(state, before) else {
        return Ok(());
    };
    let from = before.and_then(|id| id.parse().ok());
    let to = state.channel_id.map(|id| id.get());
    let Some(passage) = Passage::of(from, to) else {
        return Ok(());
    };
    let member: Option<Member> = state.member.as_ref().and_then(described);
    let stayed = seen
        .there_since
        .map(|since| Ord::max(seen.at - since, TimeDelta::zero()));

    let db = &heard.engine.db;
    let told = Told {
        guild: guild.get(),
        user: state.user_id.get(),
        tag: member.as_ref().map(|member| member.user.tag()),
        passage,
        stayed,
        at: seen.at,
    };
    let saved = match &member {
        Some(member) => {
            let minutes = stayed.map_or(0, |stayed| stayed.num_minutes());
            let minutes = i32::try_from(minutes).unwrap_or(i32::MAX);
            staff_activity::add(told.guild, told.user, 0, minutes);
            keep(db, guild_id, member, &told, seen.there_since).await
        }
        None => Ok(()),
    };
    // Who did it is only known seconds later: not in the place of the next events.
    let db = db.clone();
    tokio::spawn(async move { told.tell(&db).await });
    Ok(saved?)
}

/// On the profile of the member, in a single write.
async fn keep(
    db: &ADb,
    guild_id: &str,
    member: &Member,
    told: &Told,
    there_since: Option<NaiveDateTime>,
) -> Result<(), DbErr> {
    let seconds = told.stayed.map_or(0, |stayed| stayed.num_seconds());
    let mut added = Added {
        voice_seconds: i32::try_from(seconds).unwrap_or(i32::MAX),
        ..Added::default()
    };
    let mut row = of_member(guild_id, member);
    let last_channel = match told.passage {
        Passage::In(to) | Passage::Between(_, to) => {
            added.voice_sessions = 1;
            row.voice_last_joined_at = Set(Some(told.at));
            to
        }
        Passage::Out(from) => {
            if there_since.is_some() {
                row.voice_last_joined_at = Set(there_since);
            }
            from
        }
    };
    row.voice_last_channel_id = Set(Some(last_channel.to_string()));
    if !matches!(told.passage, Passage::In(_)) {
        row.voice_last_left_at = Set(Some(told.at));
    }
    profiles::save(db, guild_id, row, added).await
}

fn text(lang: Lang, name: &str) -> String {
    said(lang, &format!("y5_advancedLogs_{name}"))
}

fn named(channel: u64) -> String {
    format!("<#{channel}>")
}

impl Told {
    async fn tell(self, db: &ADb) {
        let lang = lang_of(db, self.guild).await;
        let user = self.user;
        let tag = self.tag.clone().unwrap_or_else(|| {
            let id = user.to_string();
            said_with(lang, "y5_advancedLogs_user_fallback", &[("id", &id)])
        });
        let stayed = self.stayed.map(length);
        let stayed = stayed.unwrap_or_else(|| text(lang, "unknown"));
        let kind = self.passage.kind();
        let (channel, mut fields, by) = match self.passage {
            Passage::In(to) => {
                let member = Who {
                    id: user.to_string(),
                    tag: tag.clone(),
                    reason: None,
                };
                let fields = vec![(text(lang, "channel"), named(to), true)];
                (to, fields, Some(member))
            }
            Passage::Out(from) => {
                let fields = vec![
                    (text(lang, "channel"), named(from), true),
                    (text(lang, "voice_time"), stayed, true),
                ];
                let by = self.author(db, VoiceAct::Disconnect, None).await;
                (from, fields, by)
            }
            Passage::Between(from, to) => {
                let fields = vec![
                    (text(lang, "from"), named(from), true),
                    (text(lang, "to"), named(to), true),
                    (text(lang, "previous_time"), stayed, false),
                ];
                let by = self.author(db, VoiceAct::Move, Some(to)).await;
                // The journal only looks at the channel they are in now.
                if self.is_left_out(db, from).await {
                    return;
                }
                (to, fields, by)
            }
        };
        let label = match self.passage {
            Passage::In(_) => None,
            Passage::Out(_) => Some("disconnected_by"),
            Passage::Between(..) => Some("moved_by"),
        };
        if let (Some(label), Some(who)) = (label, &by) {
            fields.push((text(lang, label), who.named(), true));
        }
        let entry = Entry {
            guild: self.guild,
            channel: Some(channel),
            kind,
            embed: Embed {
                title: text(lang, kind),
                color: COLOUR,
                description: Some(format!("{tag} (<@{user}>)")),
                fields,
                timestamp: iso_date(&self.at),
                ..Embed::default()
            },
            by,
            buttons: vec![case_button(user, lang).await],
            files: Vec::new(),
        };
        journal::tell(db, lang, entry).await;
    }

    /// Who moved or disconnected them: what this bot does is announced, the audit log is
    /// asked for the rest. Nobody rather than a wrong name.
    async fn author(&self, db: &ADb, act: VoiceAct, to: Option<u64>) -> Option<Who> {
        let (guild_id, user_id) = (self.guild.to_string(), self.user.to_string());
        let nowhere: [&str; 0] = [];
        let route = publishing::route(db, &guild_id, self.passage.kind(), &nowhere).await;
        if !matches!(route, Ok(Some(_))) {
            // What the entries count from now on won't be read: it would be taken for
            // the next act.
            attribution::forget(self.guild, act).await;
            return None;
        }
        if let Some(label) = voice_intents::taken(&guild_id, &user_id, act).await {
            return Some(Who {
                id: String::new(),
                tag: label,
                reason: None,
            });
        }
        let user = batches::who(self.guild, act, to).await?;
        Some(author_of(self.guild, user, None).await)
    }

    /// Whether the server leaves the channel, or what it is in, out of its journals.
    async fn is_left_out(&self, db: &ADb, channel: u64) -> bool {
        let guild_id = self.guild.to_string();
        let place = places::counted_in(channel, None).await;
        let sources = [channel.to_string(), place.to_string()];
        let route = publishing::route(db, &guild_id, self.passage.kind(), &sources).await;
        matches!(route, Ok(None))
    }
}

fn length(lasted: TimeDelta) -> String {
    let seconds = lasted.num_seconds();
    let (hours, minutes, seconds) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    if hours > 0 {
        format!("{hours}h {minutes}m {seconds}s")
    } else if minutes > 0 {
        format!("{minutes}m {seconds}s")
    } else {
        format!("{seconds}s")
    }
}
