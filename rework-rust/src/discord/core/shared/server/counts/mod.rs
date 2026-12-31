//! What each use of the bot leaves in the database: its line in the journal, how often it is
//! used, how long it takes. Added up in memory, as nobody waits for it.
pub mod adding_up;
mod rows;

use std::sync::{Mutex, MutexGuard};

use runique::prelude::*;

use self::rows::{write_counts, write_journal};
use crate::{
    module::Place,
    sending::calls::{Call, CommandCall},
};
use base_database::db::now;
use base_discord::server_content::server;
use base_locks::LockAnyway;
use entities_settings::dashboard_audit_log as journal;

/// The module of the commands that have none.
pub const NO_MODULE: &str = "core";
const JOURNAL_PERIOD: Duration = Duration::from_secs(5);
const COUNTS_PERIOD: Duration = Duration::from_secs(60);
/// Past it, a new member of the day isn't told from one already seen.
const MOST_SEEN: usize = 200_000;
/// Ten minutes: a longer command is one that got stuck.
const LONGEST_MS: i32 = 600_000;

#[derive(Default)]
struct Waiting {
    journal: Vec<journal::ActiveModel>,
    /// By server (`DM` without one), command and member.
    uses: HashMap<(String, String, String), i32>,
    /// By server, day, command with its subcommand, and member.
    days: HashMap<(String, String, String, String), Day>,
    /// By server, module and day.
    modules: HashMap<(String, String, String), Module>,
    /// The members who did something, by server.
    gestures: HashMap<(String, String), i32>,
    seen: Seen,
}

#[derive(Default)]
struct Day {
    uses: i32,
    errors: i32,
    total_ms: i32,
}

/// How a module answered.
#[derive(Default)]
struct Module {
    runs: i32,
    errors: i32,
    total_ms: f64,
    longest_ms: f64,
    shortest_ms: Option<f64>,
    /// Counted only where the server lets its members be counted.
    counted_commands: i32,
    counted_components: i32,
    new_members: i32,
}

/// Who used which module today.
#[derive(Default)]
struct Seen {
    day: String,
    members: HashSet<(String, String, String)>,
}

static WAITING: LazyLock<Mutex<Waiting>> = LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, Waiting> {
    WAITING.lock_anyway()
}

/// Writes what waits, from now on.
pub fn keep_writing(db: &ADb) {
    let journal_db = db.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(JOURNAL_PERIOD).await;
            write_journal(&journal_db).await;
        }
    });
    let db = db.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(COUNTS_PERIOD).await;
            write_counts(&db).await;
        }
    });
}

/// Writes all that waits, when the bot stops.
pub async fn flush(db: &ADb) {
    tokio::join!(write_journal(db), write_counts(db));
}

/// The server and the member of a call that may be counted: not a robot, on a server
/// that lets its members be counted.
fn counted(call: &Call) -> Option<(&String, &String)> {
    let settings = call.settings.as_ref()?;
    (settings.analytics_enabled && !call.user.bot).then_some(())?;
    Some((call.guild_id.as_ref()?, &call.user_id))
}

/// Someone who asks something of the bot is there, even if they never write.
pub fn count_gesture(call: &Call) {
    if let Some((guild_id, user_id)) = counted(call) {
        let key = (guild_id.clone(), user_id.clone());
        *waiting().gestures.entry(key).or_default() += 1;
    }
}

/// Notes the command in the journal of its server.
pub async fn note(call: &CommandCall) {
    let (Some(guild_id), Some(_)) = (&call.guild_id, &call.settings) else {
        return;
    };
    let (action, details) = journal_words(call);
    let server = server::server(guild_id).await.ok();
    let context = server
        .as_deref()
        .and_then(Option::as_ref)
        .map_or_else(|| "Discord".to_string(), |server| server.name.clone());
    waiting().journal.push(journal::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.clone()),
        channel_id: Set(call.channel_ids.first().cloned()),
        user: Set(format!("{} (<@{}>)", call.user_tag(), call.user_id)),
        action: Set(action),
        context: Set(context),
        module: Set("Commandes".to_string()),
        event_type: Set("Discord".to_string()),
        details: Set(details),
        date_iso: Set(now()),
        ..Default::default()
    });
}

/// What the journal says was done, then how.
fn journal_words(call: &CommandCall) -> (String, String) {
    let name = &call.command.name;
    let target = call.command.target_id.map(|id| id.to_string());
    let target = target.unwrap_or_default();
    let details = match Place::of(call.command.kind) {
        Some(Place::OnMember) => format!(
            "Commande de menu contextuel \"{name}\" exécutée sur l'utilisateur <@{target}> ({target})."
        ),
        Some(Place::OnMessage) => format!(
            "Commande de menu contextuel de message \"{name}\" exécutée sur le message {target}."
        ),
        _ => {
            let arguments = call.arguments();
            let mut details = format!("Commande slash /{name} exécutée.");
            if !arguments.is_empty() {
                details.push_str(" Arguments: ");
                details.push_str(&arguments);
            }
            return (format!("Commande /{name}"), details);
        }
    };
    (format!("Menu contextuel: {name}"), details)
}

/// Counts a typed command that ended well.
pub fn count_use(call: &CommandCall) {
    let guild_id = call.guild_id.clone().unwrap_or_else(|| "DM".to_string());
    let key = (guild_id, call.command.name.clone(), call.user_id.clone());
    *waiting().uses.entry(key).or_default() += 1;
}

/// Counts a typed command in the statistics of its day, even refused.
pub fn count_command(call: &CommandCall, took: Duration, is_done: bool) {
    let Some((guild_id, user_id)) = counted(call) else {
        return;
    };
    let key = (guild_id.clone(), today(), call.label(), user_id.clone());
    let mut waiting = waiting();
    let day = waiting.days.entry(key).or_default();
    day.uses += 1;
    day.errors += i32::from(!is_done);
    day.total_ms = day.total_ms.saturating_add(in_ms(took).min(LONGEST_MS));
}

/// Which way a module was called.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    Command,
    /// A button, a menu or a form.
    Component,
}

/// One use of a module.
pub struct Use {
    pub gesture: Gesture,
    pub took: Duration,
    pub is_done: bool,
    /// Whether who used it may be counted.
    pub is_shown: bool,
}

/// Counts what a module did, well or not.
pub fn count_module(call: &Call, module: &str, use_of_it: &Use) {
    let (Some(guild_id), Some(settings)) = (&call.guild_id, &call.settings) else {
        return;
    };
    let (today, ms) = (today(), f64::from(in_ms(use_of_it.took)));
    let mut waiting = waiting();
    let who = counted(call).filter(|_| use_of_it.is_shown);
    let is_new = who.is_some_and(|(_, user_id)| {
        let member = (guild_id.clone(), module.to_string(), user_id.clone());
        waiting.seen.is_new(&today, member)
    });
    let key = (guild_id.clone(), module.to_string(), today);
    let line = waiting.modules.entry(key).or_default();
    line.runs += 1;
    line.errors += i32::from(!use_of_it.is_done);
    line.total_ms += ms;
    line.longest_ms = line.longest_ms.max(ms);
    line.shortest_ms = Some(line.shortest_ms.map_or(ms, |shortest| shortest.min(ms)));
    if settings.analytics_enabled {
        match use_of_it.gesture {
            Gesture::Command => line.counted_commands += 1,
            Gesture::Component => line.counted_components += 1,
        }
    }
    line.new_members += i32::from(is_new);
}

fn today() -> String {
    Utc::now().format("%Y-%m-%d").to_string()
}

fn in_ms(took: Duration) -> i32 {
    i32::try_from(took.as_millis()).unwrap_or(i32::MAX)
}

impl Seen {
    fn is_new(&mut self, today: &str, member: (String, String, String)) -> bool {
        if self.day != today {
            self.members.clear();
            self.day = today.to_string();
        }
        self.members.len() < MOST_SEEN && self.members.insert(member)
    }
}
