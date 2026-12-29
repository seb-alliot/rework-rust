//! `/api/dashboard/guilds/{guild_id}/logs/{activity,entries,views}`: the journal
//! as the page of the logs shows it, read by period, by part and by filter. The
//! totals are counted by the database.
pub mod activity;
pub mod entries;
pub mod periods;
pub mod saved_views;
pub mod sensitive_actions;

use runique::sea_orm::Condition;
use runique::{db::sql_dialect::like_pattern, prelude::*, translation::t, utils::aliases::ADb};

use super::LOGS;
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_settings::dashboard_audit_log::Column;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
};
use periods::{Period, Span};

/// The section of what the staff does on the dashboard.
const ACTIVITY: &str = "activity";
/// What the bot writes as the kind of what happens on Discord itself.
const DISCORD_EVENT: &str = "Discord";
const MOST_VALUES: usize = 50;
const LONGEST_VALUE: usize = 100;

/// Which of the two journals of the table.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Staff,
    Discord,
}

impl Source {
    fn named(name: &str) -> Option<Self> {
        match name {
            "staff" => Some(Self::Staff),
            "discord" => Some(Self::Discord),
            _ => None,
        }
    }
}

#[derive(Clone, Default)]
pub struct Filters {
    /// Names, or identifiers.
    pub who: Vec<String>,
    pub modules: Vec<String>,
    pub channels: Vec<String>,
    pub search: String,
}

/// Refuses who may not read this journal.
pub async fn check_read(db: &ADb, member: &InGuild, source: Source) -> Result<(), Failure> {
    let sections = Sections::of(db, member, LOGS).await?;
    let section = match source {
        Source::Staff => ACTIVITY,
        Source::Discord => LOGS,
    };
    if member.access.can_manage_settings() || !sections.hides(section) {
        Ok(())
    } else {
        Err(sections::closed(section))
    }
}

pub(super) fn is_identifier(text: &str) -> bool {
    (5..=25).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

impl Filters {
    /// Those of an address: repeated, or separated by commas.
    fn asked(asked: &[(String, String)]) -> Self {
        let values = |key: &str| {
            let mut found: Vec<String> = Vec::new();
            let sent = asked.iter().filter(|(name, _)| name == key);
            for value in sent.flat_map(|(_, value)| value.split(',')) {
                let value = cut_text(value.trim(), LONGEST_VALUE);
                if !value.is_empty() && !found.iter().any(|known| known == value) {
                    found.push(value.to_string());
                    if found.len() == MOST_VALUES {
                        break;
                    }
                }
            }
            found
        };
        let mut channels = values("channel");
        channels.retain(|id| is_identifier(id));
        Self {
            who: values("who"),
            modules: values("module"),
            channels,
            search: cut_text(value_of(asked, "q").trim(), LONGEST_VALUE).to_string(),
        }
    }

    /// The entries of `source` they keep, between two instants.
    pub(super) fn condition(
        &self,
        guild_id: &str,
        source: Source,
        span: (Instant, Instant),
    ) -> Condition {
        let of_source = match source {
            Source::Discord => Column::EventType.eq(DISCORD_EVENT),
            Source::Staff => Column::EventType.ne(DISCORD_EVENT),
        };
        let mut wanted = Condition::all()
            .add(Column::GuildId.eq(guild_id))
            .add(of_source)
            .add(Column::DateIso.gte(span.0.naive_utc()))
            .add(Column::DateIso.lt(span.1.naive_utc()));
        if !self.who.is_empty() {
            let mut anyone = Condition::any();
            for who in &self.who {
                if is_identifier(who) {
                    anyone = anyone.add(Column::User.like(like_pattern("%(", who, ")%")));
                    continue;
                }
                anyone = anyone.add(Column::User.ilike(like_pattern("%", who, "%")));
                // What Discord told names first the member it is about, in its
                // details: the page shows that name, the bot only searches `user`.
                if source == Source::Discord {
                    anyone = anyone.add(Column::Details.ilike(like_pattern("", who, " (<@%")));
                }
            }
            wanted = wanted.add(anyone);
        }
        if !self.modules.is_empty() {
            wanted = wanted.add(Column::Module.is_in(self.modules.iter().map(String::as_str)));
        }
        if !self.channels.is_empty() {
            wanted = wanted.add(Column::ChannelId.is_in(self.channels.iter().map(String::as_str)));
        }
        if !self.search.is_empty() {
            let columns = [
                Column::Action,
                Column::Details,
                Column::User,
                Column::Module,
                Column::Context,
            ];
            let found = columns.into_iter().fold(Condition::any(), |any, column| {
                any.add(column.ilike(like_pattern("%", &self.search, "%")))
            });
            wanted = wanted.add(found);
        }
        wanted
    }
}

pub type Instant = DateTime<Utc>;

/// What the two readings of the journal take.
pub struct Reading<'a> {
    pub guild_id: &'a str,
    pub source: Source,
    pub filters: &'a Filters,
    pub span: Span,
}

fn value_of<'a>(asked: &'a [(String, String)], key: &str) -> &'a str {
    let found = asked.iter().find(|(name, _)| name == key);
    found.map_or("", |(_, value)| value.as_str())
}

/// The journal, the filters and the period of an address.
async fn read_query(
    db: &ADb,
    member: &InGuild,
    asked: &[(String, String)],
) -> Result<(Source, Filters, Span), Failure> {
    let Some(source) = Source::named(value_of(asked, "source")) else {
        let why = t("api.logs_source_unknown");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    check_read(db, member, source).await?;
    let period = Period::asked(
        value_of(asked, "period"),
        value_of(asked, "from"),
        value_of(asked, "to"),
    );
    Ok((source, Filters::asked(asked), period.span(Utc::now())))
}

type AskedValues = Query<Vec<(String, String)>>;

/// `GET /logs/activity`: how much happened, by day, by week or by month.
pub async fn read_activity(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): AskedValues,
) -> Result<Response, Failure> {
    let (source, filters, span) = read_query(&engine.db, &member, &asked).await?;
    let reading = Reading {
        guild_id: &member.guild_id,
        source,
        filters: &filters,
        span,
    };
    let zone = value_of(&asked, "tz")
        .parse()
        .unwrap_or(runique::chrono_tz::UTC);
    Ok(Json(activity::count(&engine.db, &reading, &zone).await?).into_response())
}

/// `GET /logs/entries`: the latest first, a page at a time.
pub async fn read_entries(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): AskedValues,
) -> Result<Response, Failure> {
    let (source, filters, span) = read_query(&engine.db, &member, &asked).await?;
    let reading = Reading {
        guild_id: &member.guild_id,
        source,
        filters: &filters,
        span,
    };
    let limit = value_of(&asked, "limit").parse::<u64>().ok();
    let limit = limit.filter(|limit| *limit > 0).unwrap_or(50).min(100);
    let cursor = Some(value_of(&asked, "cursor")).filter(|cursor| !cursor.is_empty());
    Ok(Json(entries::page(&engine.db, &reading, cursor, limit).await?).into_response())
}
