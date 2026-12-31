//! `/admin stats`: the figures of Kotbo, and what the modules do on the server.
use std::cmp::Reverse;

use runique::{prelude::*, translation::Lang};

use base_discord::{requests::messages::Message, server_content::emojis::Emojis};
use discord_shared::{
    checks::failures::Failed, screens::panels, sending::calls::CommandCall, server::uptime,
};
use entities_sanctions::sanction::{self, SanctionStatus};
use entities_servers::{guild, member_profile};
use guild_core::modules::usage::{COUNTED, Days, USUAL_DAYS, activations, ranking, speeds, usages};

use super::{panel, refusal, state, text, text_with};

/// The modules listed at the most: Discord counts the parts of a message.
const MOST_LISTED: usize = 15;

pub async fn show(call: &CommandCall, guild_id: &str, emojis: &Emojis) -> Result<(), Failed> {
    let lang = call.lang;
    let asked = call.text("module").filter(|name| !name.is_empty());
    if let Some(unknown) = asked.filter(|name| !COUNTED.contains(name)) {
        let title = text(lang, "unknown_module_title");
        let why = text_with(lang, "unknown_module_desc", &[("module", unknown)]);
        let refusal = panels::refusal(emojis, &title, &why);
        return call.answer_privately(&refusal).await;
    }
    call.answer_later_privately().await?;
    let stats = Stats {
        db: &call.engine.db,
        lang,
        guild_id,
        emojis,
        module: asked,
        days: call.integer("period").unwrap_or(USUAL_DAYS),
    };
    let shown = match call.text("type").unwrap_or_default() {
        "modules" => stats.most_used().await,
        "activation" => stats.turned_on().await,
        "usage" => stats.usage().await,
        "performance" => stats.speed().await,
        _ => stats.of_kotbo().await,
    };
    let shown = shown.unwrap_or_else(|error| {
        tracing::error!(%error, guild_id, "statistiques de /admin illisibles");
        refusal(lang, emojis, &text(lang, "stats_failed"))
    });
    call.edit_answer(&shown).await
}

struct Stats<'a> {
    db: &'a ADb,
    lang: Lang,
    guild_id: &'a str,
    emojis: &'a Emojis,
    /// The only module looked at.
    module: Option<&'a str>,
    days: i64,
}

impl Stats<'_> {
    async fn of_kotbo(&self) -> Result<Message, DbErr> {
        let (servers, members, sanctions) = tokio::try_join!(
            search!(guild::Entity).count(self.db),
            search!(member_profile::Entity).count(self.db),
            search!(sanction::Entity => Status eq SanctionStatus::Active).count(self.db),
        )?;
        let running = uptime::so_far().as_secs();
        let (hours, minutes, seconds) = (running / 3600, running % 3600 / 60, running % 60);
        let mut parts = vec![
            format!("**{}**\n{servers}", self.text("global_servers")),
            format!("**{}**\n{members}", self.text("global_users")),
            format!("**{}**\n{sanctions}", self.text("global_sanctions")),
            format!("**Uptime**\n{hours}h {minutes}m {seconds}s"),
        ];
        if let Some(memory) = memory_in_megabytes() {
            parts.push(format!("**{}**\n{memory} MB", self.text("global_memory")));
        }
        Ok(panel(self.title("global_title"), self.period(), parts))
    }

    async fn most_used(&self) -> Result<Message, DbErr> {
        let days = self.days();
        let (usage, speed) = tokio::try_join!(
            usages(self.db, self.guild_id, None, &days),
            speeds(self.db, self.guild_id, None, &days),
        )?;
        let ranks = ranking(&usage, &speed).into_iter().enumerate();
        let parts = ranks.map(|(place, rank)| {
            let values = [
                ("usage", &*rank.total_usage.to_string()),
                ("ms", &rounded(rank.avg_execution_time_ms)),
                ("errors", &rounded(rank.error_rate)),
            ];
            let line = text_with(self.lang, "modules_line", &values);
            numbered(place, &rank.module_name, &line)
        });
        let period = text_with(self.lang, "period_top", &[("days", &self.days.to_string())]);
        Ok(panel(self.title("modules_title"), period, parts))
    }

    async fn turned_on(&self) -> Result<Message, DbErr> {
        let modules = activations(self.db, self.guild_id).await?;
        let on = modules.iter().filter(|module| module.enabled).count();
        let off = (modules.len() - on).to_string();
        let count = format!(
            "{} {} | {} {}",
            self.emojis.draw(":success:"),
            text_with(
                self.lang,
                "activation_summary",
                &[("enabled", &on.to_string())]
            ),
            self.emojis.draw(":error:"),
            text_with(self.lang, "activation_summary_off", &[("disabled", &off)]),
        );
        let parts = modules.iter().take(MOST_LISTED).map(|module| {
            let state = state(self.lang, self.emojis, module.enabled);
            format!("**{}**\n{state}", module.module_name)
        });
        Ok(panel(self.title("activation_title"), count, parts))
    }

    async fn usage(&self) -> Result<Message, DbErr> {
        #[derive(Default)]
        struct Used {
            total: i64,
            commands: i64,
            api: i64,
            events: i64,
        }

        let lines = usages(self.db, self.guild_id, self.module, &self.days()).await?;
        let mut modules: Vec<(&str, Used)> = Vec::new();
        for line in &lines {
            let used = of_module(&mut modules, &line.module_name);
            used.total += i64::from(line.total_usage);
            used.commands += i64::from(line.command_executions);
            used.api += i64::from(line.api_calls);
            used.events += i64::from(line.event_triggers);
        }
        modules.sort_by_key(|(_, used)| Reverse(used.total));
        let modules = modules.iter().take(MOST_LISTED).enumerate();
        let parts = modules.map(|(place, (name, used))| {
            let line = format!(
                "Total: {} | Cmd: {} | API: {} | Events: {}",
                used.total, used.commands, used.api, used.events
            );
            numbered(place, name, &line)
        });
        let period = self.period_and_module();
        Ok(panel(self.title("usage_title"), period, parts))
    }

    async fn speed(&self) -> Result<Message, DbErr> {
        #[derive(Default)]
        struct Runs {
            count: i64,
            errors: i64,
            time: f64,
        }

        let lines = speeds(self.db, self.guild_id, self.module, &self.days()).await?;
        let mut modules: Vec<(&str, Runs)> = Vec::new();
        for line in &lines {
            let runs = of_module(&mut modules, &line.module_name);
            runs.count += i64::from(line.total_executions);
            runs.errors += i64::from(line.error_count);
            runs.time += line.avg_execution_time_ms * f64::from(line.total_executions);
        }
        modules.sort_by_key(|(_, runs)| Reverse(runs.count));
        let modules = modules.iter().take(MOST_LISTED).enumerate();
        let parts = modules.map(|(place, (name, runs))| {
            let count = runs.count.max(1) as f64;
            let values = [
                ("runs", &*runs.count.to_string()),
                ("ms", &rounded(runs.time / count)),
                ("errors", &rounded(runs.errors as f64 / count * 100.0)),
            ];
            let line = text_with(self.lang, "performance_line", &values);
            numbered(place, name, &line)
        });
        let period = self.period_and_module();
        Ok(panel(self.title("performance_title"), period, parts))
    }

    fn days(&self) -> Days {
        Days::last(Some(self.days))
    }

    fn text(&self, name: &str) -> String {
        text(self.lang, name)
    }

    fn title(&self, name: &str) -> String {
        format!("{} {}", self.emojis.draw(":stats:"), self.text(name))
    }

    fn period(&self) -> String {
        text_with(self.lang, "period", &[("days", &self.days.to_string())])
    }

    fn period_and_module(&self) -> String {
        let module = self.module.map(|module| {
            let values = [("module", module)];
            text_with(self.lang, "period_module", &values)
        });
        self.period() + &module.unwrap_or_default()
    }
}

/// What was added up of a module, begun when it is met for the first time.
fn of_module<'a, 'name, T: Default>(
    modules: &'a mut Vec<(&'name str, T)>,
    name: &'name str,
) -> &'a mut T {
    let place = modules.iter().position(|(known, _)| *known == name);
    let place = place.unwrap_or_else(|| {
        modules.push((name, T::default()));
        modules.len() - 1
    });
    &mut modules[place].1
}

fn numbered(place: usize, module: &str, line: &str) -> String {
    format!("**{}. {module}**\n{line}", place + 1)
}

fn rounded(number: f64) -> String {
    format!("{}", number.round())
}

/// What the bot holds in memory. Only Linux says it in a file.
fn memory_in_megabytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?;
    let kilobytes: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(kilobytes / 1024)
}
