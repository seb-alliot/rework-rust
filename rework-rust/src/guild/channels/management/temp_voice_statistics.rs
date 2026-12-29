//! `GET /api/dashboard/guilds/{guild_id}/channels-management/temp-voice/stats`: how
//! the temporary voice channels are used. The bot remembers who opened each one, and
//! when, once Discord has forgotten it.
use runique::chrono::{NaiveDate, NaiveTime, TimeDelta, Utc};
use runique::sea_orm::QueryTrait;
use runique::{prelude::*, utils::aliases::ADb};

use crate::threads::auto_threads::{Doing, enter};
use base_database::db::read_column;
use base_web::response::Failure;
use entities_measures::{channel_daily_stat as stat, guild_channel_record as record};
use entities_servers::guild;
use guild_core::{
    access::Own,
    modules::plan::{FREE, opened_plan},
    network::data_server,
};

const DAYS: i64 = 30;
/// The days the free plan reads back.
const FREE_DAYS: i64 = 7;
/// The members and the categories listed.
const LISTED: usize = 10;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TempVoiceStatistics {
    pub days: i64,
    pub created: usize,
    pub creators: usize,
    /// How long a closed one lasted; `None` while none was closed.
    pub avg_minutes: Option<i64>,
    pub voice_minutes: i64,
    pub per_day: Vec<OpenedInDay>,
    pub top_creators: Vec<Creator>,
    pub categories: Vec<Category>,
}

#[derive(Serialize)]
pub struct OpenedInDay {
    pub date: String,
    pub count: usize,
}

#[derive(Serialize)]
pub struct Creator {
    pub id: String,
    pub name: Option<String>,
    pub count: usize,
}

#[derive(Serialize)]
pub struct Category {
    /// `None` outside of any category.
    pub name: Option<String>,
    pub count: usize,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    let plan = read_column::<guild::Entity, String>(
        db,
        guild::Column::Plan,
        (guild::Column::Id, guild_id),
    )
    .await?;
    let is_free = plan.is_none_or(|plan| opened_plan(&plan) == FREE);
    let days = if is_free { FREE_DAYS } else { DAYS };

    // Whole days, in UTC as those of the statistics.
    let start = Utc::now().date_naive() - TimeDelta::days(days - 1);
    let first_moment = start.and_time(NaiveTime::MIN);
    let data_id = data_server(db, guild_id).await;
    let opened = search!(
        record::Entity => GuildId eq data_id.as_str(), IsTempVoice eq true,
        CreatedAt gte first_moment
    );
    let (opened, voice_minutes) = tokio::try_join!(
        opened.all(db),
        minutes_in_them(db, guild_id, &data_id, start)
    )?;
    Ok(Json(statistics(&opened, voice_minutes, start, days)).into_response())
}

/// The minutes spent in them since `start`, in those opened before it too.
async fn minutes_in_them(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    start: NaiveDate,
) -> Result<i64, DbErr> {
    let temporary = search!(record::Entity => GuildId eq data_id, IsTempVoice eq true)
        .into_select()
        .select_only()
        .column(record::Column::ChannelId)
        .into_query();
    let minutes = search!(stat::Entity => GuildId eq guild_id, DateKey gte start.to_string())
        .into_select()
        .select_only()
        .column_as(stat::Column::VoiceMinutes.sum(), "minutes")
        .filter(stat::Column::ChannelId.in_subquery(temporary))
        .into_tuple::<Option<i64>>()
        .one(db)
        .await?;
    Ok(minutes.flatten().unwrap_or(0))
}

fn statistics(
    opened: &[record::Model],
    voice_minutes: i64,
    start: NaiveDate,
    days: i64,
) -> TempVoiceStatistics {
    let mut per_day: Vec<OpenedInDay> = (0..days)
        .map(|day| OpenedInDay {
            date: (start + TimeDelta::days(day)).to_string(),
            count: 0,
        })
        .collect();
    let mut creators: HashMap<&str, Creator> = HashMap::new();
    let mut categories: HashMap<Option<&str>, usize> = HashMap::new();
    let mut lasted = Vec::new();
    for channel in opened {
        let day = (channel.created_at.date() - start).num_days();
        let day = usize::try_from(day).ok();
        if let Some(day) = day.and_then(|day| per_day.get_mut(day)) {
            day.count += 1;
        }
        *categories
            .entry(channel.parent_name.as_deref())
            .or_default() += 1;
        if let Some(id) = channel.owner_id.as_deref() {
            let creator = creators.entry(id).or_insert_with(|| Creator {
                id: id.to_string(),
                name: channel.owner_name.clone(),
                count: 0,
            });
            creator.count += 1;
        }
        if let Some(closed) = channel.deleted_at {
            lasted.push((closed - channel.created_at).num_milliseconds() as f64 / 60_000.0);
        }
    }
    let average = lasted.iter().sum::<f64>() / lasted.len().max(1) as f64;
    let creators_count = creators.len();
    let mut top_creators: Vec<Creator> = creators.into_values().collect();
    top_creators.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.id.cmp(&b.id)));
    top_creators.truncate(LISTED);
    let mut categories: Vec<Category> = categories
        .into_iter()
        .map(|(name, count)| Category {
            name: name.map(str::to_string),
            count,
        })
        .collect();
    categories.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    categories.truncate(LISTED);
    TempVoiceStatistics {
        days,
        created: opened.len(),
        creators: creators_count,
        avg_minutes: (!lasted.is_empty()).then(|| average.round() as i64),
        voice_minutes,
        per_day,
        top_creators,
        categories,
    }
}
