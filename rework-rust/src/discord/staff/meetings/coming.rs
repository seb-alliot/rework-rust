//! Who comes to a meeting: by the buttons of its announcement, or by entering the voice
//! channel it is held in (`apps/bot/src/events/meetingEvents.ts`).
use runique::{chrono::TimeDelta, prelude::*};
use twilight_model::gateway::event::Event;

use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    module::Heard,
    screens::forms::{Form, TextField},
    sending::calls::{Call, ComponentCall, FormCall},
    server::servers::team_server,
};
use entities_servers::guild;
use entities_team::staff_meeting_presence::PresenceStatus;
use guild_staff::agenda::planned_meetings::{answers::give, own_meeting};
use guild_staff_file::{Team, line_of};

use crate::nearby::nearest;

/// Then the meeting and the answer.
pub const BUTTON: &str = "meeting_rsvp:";
/// Then the meeting.
pub const FORM: &str = "meeting_excuse_modal:";
const REASON: &str = "excuse_reason";

/// The server of the team, and the member's line in it.
struct Member {
    guild_id: String,
    line: String,
}

impl Member {
    async fn of(engine: &AEngine, guild_id: &str, user_id: &str) -> Result<Option<Self>, DbErr> {
        let guild_id = team_server(engine, guild_id).await?;
        let team = Team::of(engine, &guild_id).await;
        let line = line_of(&team, user_id).await?;
        Ok(line.map(|line| Self {
            guild_id,
            line: line.id,
        }))
    }

    /// Whether the meeting is one of theirs, and the answer kept.
    async fn answer(
        &self,
        db: &ADb,
        meeting_id: &str,
        status: PresenceStatus,
        note: &str,
    ) -> Result<bool, DbErr> {
        let Some(asked) = own_meeting(db, &self.guild_id, meeting_id).await? else {
            return Ok(false);
        };
        give(db, &self.guild_id, &asked, &self.line, status, note).await?;
        Ok(true)
    }
}

/// A button of the announcement.
pub async fn answer(call: &ComponentCall) -> Result<(), Failed> {
    let named = call.custom_id.strip_prefix(BUTTON);
    let named = named.and_then(|named| named.split_once(':'));
    let (Some((meeting_id, status)), Some(guild_id)) = (named, &call.guild_id) else {
        return Ok(());
    };
    let Ok(status) = status.parse::<PresenceStatus>() else {
        return Ok(());
    };
    let member = Member::of(&call.engine, guild_id, &call.user_id).await?;
    let Some(member) = member else {
        let refusal = said(call.lang, "x2_ih_meeting_not_staff");
        return call.answer_privately(&Message::text(refusal)).await;
    };
    let told = match status {
        PresenceStatus::Excused => return ask_why(call, meeting_id).await,
        PresenceStatus::Present => "x2_ih_meeting_present",
        PresenceStatus::Absent => "x2_ih_meeting_absent",
    };

    call.answer_later_privately().await?;
    let is_absent = status == PresenceStatus::Absent;
    let kept = member.answer(&call.engine.db, meeting_id, status, "").await;
    if !is_kept(kept, meeting_id) {
        return tell(call, said(call.lang, "x2_ih_meeting_record_error")).await;
    }
    let status = said(call.lang, told);
    let mut told = said_with(call.lang, "x2_ih_meeting_status", &[("status", &status)]);
    if is_absent {
        told.push_str(&said(call.lang, "x2_ih_meeting_auto_absence"));
    }
    tell(call, told).await
}

fn is_kept(kept: Result<bool, DbErr>, meeting_id: &str) -> bool {
    kept.unwrap_or_else(|error| {
        tracing::error!(%error, meeting_id, "réponse à une réunion non gardée");
        false
    })
}

async fn tell(call: &Call, told: String) -> Result<(), Failed> {
    call.edit_answer(&Message::text(told)).await
}

async fn ask_why(call: &ComponentCall, meeting_id: &str) -> Result<(), Failed> {
    const LONGEST_REASON: u16 = 500;

    let word = |name: &str| said(call.lang, &format!("x2_ih_meeting_excuse_{name}"));
    let reason = TextField::paragraph(REASON)
        .hint(word("placeholder"))
        .at_most(LONGEST_REASON);
    let form = Form::new(format!("{FORM}{meeting_id}"), word("title")).with(word("label"), reason);
    call.open_form(&form).await
}

/// The reason is sent.
pub async fn excuse(call: &FormCall) -> Result<(), Failed> {
    let meeting_id = call.custom_id.strip_prefix(FORM).unwrap_or_default();
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let member = Member::of(&call.engine, guild_id, &call.user_id).await?;
    let Some(member) = member else {
        return tell(call, said(call.lang, "x2_ih_excuse_member_missing")).await;
    };
    let reason = call.text(REASON).unwrap_or_default();
    let excused = PresenceStatus::Excused;
    let kept = member.answer(&call.engine.db, meeting_id, excused, reason);
    let told = if is_kept(kept.await, meeting_id) {
        said_with(call.lang, "x2_ih_excuse_saved", &[("reason", reason)])
    } else {
        said(call.lang, "x2_ih_excuse_error")
    };
    tell(call, told).await
}

/// Who enters the channel of a meeting about to start, or under way, is there.
pub async fn on_voice(heard: &Heard) -> Result<(), Failed> {
    const EARLY: TimeDelta = TimeDelta::minutes(30);
    const LATE: TimeDelta = TimeDelta::hours(4);
    const NOTE: &str = "Pointage automatique (Vocal)";

    let (Event::VoiceStateUpdate(state), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let is_bot = state.member.as_ref().is_none_or(|member| member.user.bot);
    let entered = state.channel_id.map(|id| id.to_string());
    let Some(channel_id) = entered.filter(|_| !is_bot) else {
        return Ok(());
    };
    // Muted, or their camera on: they were there already.
    if heard.voice_before.as_ref() == Some(&channel_id) {
        return Ok(());
    }
    let (engine, db) = (&heard.engine, &heard.engine.db);
    let team: Option<String> = search!(guild::Entity => MeetingVoiceChannelId eq channel_id)
        .into_select()
        .select_only()
        .column(guild::Column::Id)
        .into_tuple()
        .one(db)
        .await?;
    let Some(team) = team else {
        return Ok(());
    };
    let Some(held) = nearest(db, &team, LATE, EARLY).await? else {
        return Ok(());
    };
    let user_id = state.user_id.to_string();
    let member = Member::of(engine, guild_id, &user_id).await?;
    let Some(member) = member.filter(|member| member.guild_id == team) else {
        return Ok(());
    };
    give(
        db,
        &team,
        &held,
        &member.line,
        PresenceStatus::Present,
        NOTE,
    )
    .await?;
    Ok(())
}
