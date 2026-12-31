//! `/profil`: the file of a member of the staff, for the others of the staff
//! (`apps/bot/src/commands/profile/profil.ts`).
use runique::{chrono::TimeDelta, prelude::*, translation::Lang};

use super::{is_in_staff, refusal, refuse_outside_servers};
use base_database::db::now;
use base_discord::{requests::messages::components::Component, server_content::emojis::Emojis};
use base_writing::{format::grouped_number, sent_values::shortened};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        account_picture::AccountPicture,
        panels::{DANGER, PRIMARY, Panel},
    },
    sending::calls::CommandCall,
};
use entities_servers::member_profile as profile;
use entities_team::{
    staff_blacklist as blacklist,
    testing_period::{self as period, TestingPeriodStatus},
};
use guild_staff::team::staff_profile::{Rows, Visibility, totals};

/// The days the activity is counted over.
const DAYS_COUNTED: usize = 30;
/// How many warnings, notes and days are listed.
const LISTED: usize = 5;
/// The longest reason or note of a list.
const LONGEST_LINE: usize = 60;
const LONGEST_CHANGE: usize = 400;

pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse_outside_servers(call, "x1_profil_guild_only").await;
    };
    call.answer_later_privately().await?;
    let db = &call.engine.db;
    if !is_in_staff(db, guild_id, &call.user_id).await? {
        let why = said(call.lang, "x1_profil_staff_only");
        return call.edit_answer(&refusal(&why).await).await;
    }

    let target = call.member("utilisateur");
    let user = target.map_or(&call.user, |target| target.user);
    let user_id = user.id.to_string();
    let rows = Rows::of(db, guild_id, &user_id, Visibility::WHOLE).await;
    let rows = match rows {
        Ok(Some(rows)) => rows,
        Ok(None) => {
            let values = [("name", user.name.as_str())];
            let why = said_with(call.lang, "x1_profil_not_staff", &values);
            return call.edit_answer(&refusal(&why).await).await;
        }
        Err(error) => {
            tracing::error!(%error, guild_id, user_id, "profil du staff illisible");
            let why = said(call.lang, "x1_profil_error");
            return call.edit_answer(&refusal(&why).await).await;
        }
    };
    let file = File {
        rows: &rows,
        lang: call.lang,
        account_name: &user.name,
    };
    let emojis = Emojis::of_discord().await;
    let panel = file.drawn(&user_id, user.picture(), &emojis);
    call.edit_answer(&panel.drawn(&emojis)).await
}

struct File<'a> {
    rows: &'a Rows,
    lang: Lang,
    account_name: &'a str,
}

impl File<'_> {
    fn drawn(&self, user_id: &str, picture: String, emojis: &Emojis) -> Panel {
        let rows = self.rows;
        let now = now();
        let kept_out = rows
            .blacklist
            .iter()
            .find(|entry| entry.is_active && entry.end_date.is_none_or(|end| end > now));
        let shown = rows.public_profile.as_ref();
        let kept_name = rows.staff.display_name.as_deref();
        let name = kept_name
            .or(rows.staff.username.as_deref())
            .unwrap_or(self.account_name);

        let text = |lines: Vec<String>| Component::text(emojis.draw(&lines.join("\n")));
        let mut parts = vec![
            Component::text(format!("<@{user_id}>")),
            Component::separator(true),
            text(self.place(now)),
            text(self.activity()),
        ];
        if let Some(shown) = shown {
            parts.push(text(self.contact(shown)));
            parts.push(text(self.signals()));
        }
        if let Some(entry) = kept_out {
            parts.push(Component::separator(true));
            parts.push(text(self.blacklist(entry)));
        }
        // The one they are in, else the last one.
        let is_ongoing = |period: &&period::Model| period.status == TestingPeriodStatus::Ongoing;
        let trial = rows.periods.iter().find(is_ongoing);
        if let Some(trial) = trial.or(rows.periods.first()) {
            parts.push(text(self.trial(trial)));
        }
        parts.extend(self.lists().into_iter().flatten().map(text));

        let kept_picture = shown.and_then(|shown| shown.avatar_url.clone());
        Panel {
            color: if kept_out.is_some() { DANGER } else { PRIMARY },
            title: emojis.draw(&self.titled("profile", "title", &[("name", name)])),
            picture: Some(kept_picture.unwrap_or(picture)),
            parts,
            footer: said(self.lang, "x1_profil_footer"),
        }
    }

    /// The text `name` with its `values`.
    fn said(&self, name: &str, values: &[(&str, &str)]) -> String {
        said_with(self.lang, &format!("x1_profil_{name}"), values)
    }

    /// The same behind the emoji `sign`.
    fn titled(&self, sign: &str, name: &str, values: &[(&str, &str)]) -> String {
        format!(":{sign}: {}", self.said(name, values))
    }

    /// The title of a block.
    fn heading(&self, sign: &str, name: &str) -> String {
        format!("**:{sign}:** {}", self.said(name, &[]))
    }

    fn line(&self, name: &str, values: &[(&str, &str)]) -> String {
        self.titled("dot", name, values)
    }

    fn counted(&self, name: &str, count: impl ToString) -> String {
        self.line(name, &[("n", &count.to_string())])
    }

    fn place(&self, now: NaiveDateTime) -> Vec<String> {
        let staff = &self.rows.staff;
        let grade = match staff.grade.as_str() {
            "HELPER" => ":shield: Helper".to_string(),
            "MODERATOR" => self.titled("moderation", "g_moderator", &[]),
            "ADMIN" => ":settings: Admin".to_string(),
            "OWNER" => self.titled("crown", "g_owner", &[]),
            other => other.to_string(),
        };
        let since = lasted(now - staff.current_role_started_at);
        [
            ("grade", grade),
            ("since_grade", since),
            ("staff_since", day(staff.joined_staff_at)),
        ]
        .map(|(name, value)| self.titled("arrow", name, &[("value", &value)]))
        .into()
    }

    fn activity(&self) -> Vec<String> {
        let rows = self.rows;
        let recent = &rows.days[..rows.days.len().min(DAYS_COUNTED)];
        let (messages, minutes) = totals(recent);
        let written = |count| grouped_number(count, self.lang.code());
        let warnings = rows.warnings.iter().filter(|warning| warning.is_active);
        vec![
            self.heading("stats", "activity"),
            self.counted("messages", written(messages)),
            self.counted("voice", written(minutes)),
            self.counted("active_warns", warnings.count()),
            self.counted("sanctions", rows.warnings.len() + rows.blacklist.len()),
        ]
    }

    fn contact(&self, shown: &profile::Model) -> Vec<String> {
        let names = [&shown.display_name, &shown.global_name, &shown.username];
        let name = names.into_iter().find_map(|name| name.as_deref());
        let date = |date: Option<NaiveDateTime>| date.map_or_else(|| "-".to_string(), day);
        let mut lines = vec![self.heading("info", "contact")];
        lines.extend(
            [
                ("nickname", name.unwrap_or(self.account_name).to_string()),
                ("tag", shown.user_tag.clone().unwrap_or_else(|| "-".into())),
                ("account", date(shown.account_created_at)),
                ("joined", date(shown.guild_joined_at)),
            ]
            .map(|(name, value)| self.line(name, &[("value", &value)])),
        );
        lines
    }

    fn signals(&self) -> Vec<String> {
        let rows = self.rows;
        let notes = [
            ("written", &*rows.notes_written.len().to_string()),
            ("received", &rows.notes_about.len().to_string()),
        ];
        let others = [
            ("tests", &*rows.periods.len().to_string()),
            ("keys", &rows.keys.len().to_string()),
        ];
        vec![
            self.heading("shield", "signals"),
            self.line("notes", &notes),
            self.line("tests_keys", &others),
        ]
    }

    fn blacklist(&self, entry: &blacklist::Model) -> Vec<String> {
        let end = entry.end_date.map_or_else(|| "-".to_string(), day);
        let dates = [("start", &*day(entry.start_date)), ("end", &end)];
        vec![
            self.heading("ban", "blacklist"),
            self.line("reason", &[("value", &entry.reason)]),
            self.line("bl_dates", &dates),
        ]
    }

    fn trial(&self, trial: &period::Model) -> Vec<String> {
        let rows = self.rows;
        let status = match trial.status {
            TestingPeriodStatus::Passed => self.titled("success", "tp_passed", &[]),
            TestingPeriodStatus::Failed => self.titled("error", "tp_failed", &[]),
            TestingPeriodStatus::Ongoing => format!("⏳ {}", self.said("tp_ongoing", &[])),
        };
        let mentor = trial.mentor_id.as_ref().and_then(|id| rows.people.get(id));
        let mentor = mentor.map_or_else(
            || "-".to_string(),
            |mentor| format!("<@{}>", mentor.user_id),
        );
        let target = trial.target_grade.as_deref().unwrap_or("-");
        let dates = [("start", &*day(trial.start_date)), ("target", target)];
        let reports = rows.reports.iter();
        let reports = reports.filter(|report| report.period_id == trial.id);
        vec![
            self.heading("fire", "testing"),
            self.line("status", &[("value", &status)]),
            self.line("mentor", &[("value", &mentor)]),
            self.line("test_dates", &dates),
            self.counted("reports", reports.count()),
        ]
    }

    /// What was lately written of them; nothing for an empty list.
    fn lists(&self) -> [Option<Vec<String>>; 4] {
        let rows = self.rows;
        let list = |sign: &str, name: &str, lines: Vec<(NaiveDateTime, String)>| {
            let lines = lines.into_iter();
            let mut lines = lines
                .map(|(date, text)| format!(":dot: {} - {text}", day(date)))
                .peekable();
            lines.peek()?;
            let heading = self.heading(sign, name);
            Some(std::iter::once(heading).chain(lines).collect())
        };
        let last_grade = rows.grade_history.first().map(|change| {
            vec![
                self.heading("level", "last_grade"),
                format!(":dot: {} - {}", day(change.date_iso.0), change.action),
                shortened(&change.details, LONGEST_CHANGE),
            ]
        });
        let warnings = rows.warnings.iter().take(LISTED);
        let warnings = warnings.map(|one| (one.created_at, shortened(&one.reason, LONGEST_LINE)));
        let notes = rows.notes_about.iter().take(LISTED);
        let notes = notes.map(|one| (one.created_at, shortened(&one.content, LONGEST_LINE)));
        let days = rows.days.iter().take(LISTED).map(|one| {
            let values = [
                ("msgs", &*one.message_count.to_string()),
                ("mins", &one.voice_minutes.to_string()),
            ];
            (one.activity_date, self.said("activity_line", &values))
        });
        [
            last_grade,
            list("warning", "recent_warns", warnings.collect()),
            list("messages", "recent_notes", notes.collect()),
            list("calendar", "recent_activity", days.collect()),
        ]
    }
}

/// `21/12/2026`, as both languages write it.
fn day(date: NaiveDateTime) -> String {
    date.format("%d/%m/%Y").to_string()
}

/// `12j 4h`, `4h 10m`, `10m 5s`, or `5s`.
fn lasted(time: TimeDelta) -> String {
    let (days, hours) = (time.num_days(), time.num_hours() % 24);
    let (minutes, seconds) = (time.num_minutes() % 60, time.num_seconds() % 60);
    if days > 0 {
        format!("{days}j {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m {seconds}s")
    } else {
        format!("{seconds}s")
    }
}
