//! The figures of a report, read from the analyses the pages show.
use runique::{
    aliases::ADb,
    axum::body::to_bytes,
    prelude::{serde_json::from_slice, *},
    serde::de::DeserializeOwned,
};

use crate::{
    Asked,
    activity::{activity_by_day, activity_rankings},
    conversation::response_times,
    reading::periods::{Range, key},
    team::moderation_trends,
};
use base_discord::server_content::server::bot_id;
use base_web::response::Failure;
use entities_protection::{aegis_detection as aegis, spam_detection_sample as spam};
use entities_sanctions::sanction;
use entities_support::ticket;
use guild_core::{
    access::InGuild,
    network::{data_server, data_server_of},
};

/// The largest analysis read back.
const LARGEST: usize = 8 * 1024 * 1024;
const TOP: &str = "5";

#[derive(Deserialize)]
pub(super) struct Activity {
    pub(super) kpis: Kpis,
    pub(super) anomalies: Vec<Unusual>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Kpis {
    pub(super) messages: Compared,
    pub(super) active_members: Compared,
    pub(super) voice_minutes: Compared,
    pub(super) net_joins: Compared,
    pub(super) joined: i64,
    pub(super) left: i64,
}

#[derive(Deserialize)]
pub(super) struct Compared {
    pub(super) value: i64,
    pub(super) previous: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Unusual {
    pub(super) date_key: String,
    pub(super) metric: String,
    pub(super) value: i64,
    pub(super) expected: i64,
    pub(super) direction: String,
    pub(super) driver: Option<Driver>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Driver {
    pub(super) channel_id: String,
}

#[derive(Deserialize)]
struct Ranking {
    items: Vec<Ranked>,
}

#[derive(Deserialize)]
pub(super) struct Ranked {
    pub(super) id: String,
    pub(super) value: i64,
    #[serde(default)]
    pub(super) deleted: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sanctions {
    pub(super) total: i64,
    pub(super) previous_total: i64,
}

#[derive(Deserialize)]
struct Responses {
    total: Waits,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Waits {
    pub(super) turns: i64,
    pub(super) median_sec: Option<f64>,
    pub(super) unanswered_rate: Option<f64>,
}

/// Reads the analyses of `range` for the member who asks for the report.
pub(super) struct Reader<'a> {
    pub(super) engine: &'a AEngine,
    pub(super) member: &'a InGuild,
    pub(super) range: &'a Range,
}

impl Reader<'_> {
    fn asked(&self, more: &[(&str, &str)]) -> Query<Asked> {
        let mut asked = Asked::from([
            ("startDate".to_string(), key(self.range.start)),
            ("endDate".to_string(), key(self.range.end)),
        ]);
        for (name, value) in more {
            asked.insert((*name).to_string(), (*value).to_string());
        }
        Query(asked)
    }

    fn engine(&self) -> Extension<AEngine> {
        Extension(self.engine.clone())
    }

    pub(super) async fn activity(&self) -> Result<Activity, Failure> {
        let asked = self.asked(&[]);
        read_back(activity_by_day::read(self.engine(), self.member.clone(), asked).await?).await
    }

    /// The five first `members` or `channels` by messages.
    pub(super) async fn top(&self, dimension: &str) -> Result<Vec<Ranked>, Failure> {
        let asked = self.asked(&[
            ("metric", "messages"),
            ("dimension", dimension),
            ("limit", TOP),
        ]);
        let answer = activity_rankings::read(self.engine(), self.member.clone(), asked).await?;
        Ok(read_back::<Ranking>(answer).await?.items)
    }

    pub(super) async fn sanctions(&self) -> Result<Sanctions, Failure> {
        let asked = self.asked(&[]);
        read_back(moderation_trends::read(self.engine(), self.member.clone(), asked).await?).await
    }

    pub(super) async fn waits(&self) -> Result<Waits, Failure> {
        let asked = self.asked(&[]);
        let answer = response_times::read(self.engine(), self.member.clone(), asked).await?;
        Ok(read_back::<Responses>(answer).await?.total)
    }
}

async fn read_back<T: DeserializeOwned>(answer: Response) -> Result<T, Failure> {
    let body = to_bytes(answer.into_body(), LARGEST)
        .await
        .map_err(|error| DbErr::Custom(error.to_string()))?;
    Ok(from_slice(&body)?)
}

/// What the bot did over the period.
pub(super) struct Work {
    pub(super) spam: u64,
    pub(super) aegis: u64,
    pub(super) sanctions: u64,
    pub(super) tickets: u64,
}

pub(super) async fn work_of_bot(db: &ADb, guild_id: &str, range: &Range) -> Result<Work, Failure> {
    let (from, to) = range.instants();
    let data_id = data_server(db, guild_id).await;
    let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let ticket_data_id = data_server_of(db, guild_id, ticket::Entity).await;
    // Without Discord, the bot isn't known: its sanctions aren't told.
    let bot_id = bot_id().await.ok();
    let sanctions = async {
        match bot_id.as_deref() {
            Some(bot_id) => {
                search!(sanction::Entity => GuildId eq sanction_data_id.as_str(),
                    CreatedAt gte from, CreatedAt lt to, ModeratorUserId eq bot_id)
                .count(db)
                .await
            }
            None => Ok(0),
        }
    };
    let (spam, aegis, sanctions, tickets) = tokio::try_join!(
        search!(spam::Entity => GuildId eq data_id, CreatedAt gte from, CreatedAt lt to,
            Shadow eq false, Action ne "NONE")
        .count(db),
        search!(aegis::Entity => GuildId eq guild_id, CreatedAt gte from, CreatedAt lt to,
            Action not_in ["NONE", "REVIEW"], Status ne "DISMISSED")
        .count(db),
        sanctions,
        search!(ticket::Entity => GuildId eq ticket_data_id, ClosedAt gte from, ClosedAt lt to)
            .count(db),
    )?;
    Ok(Work {
        spam,
        aegis,
        sanctions,
        tickets,
    })
}
