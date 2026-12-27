//! The channels ranked, the threads with theirs, those Discord has forgotten
//! under the name they had.
use runique::prelude::*;

use super::ranking::{OpenedBy, Ranked, RankedItem, Ranking};
use crate::{
    activity::counters::{By, rows},
    discord_server,
    remembered_channels::remembered,
    share,
};
use base_discord::server_content::server::Server;

/// The channel `id` counts for: a thread counts for its channel.
fn around<'a>(server: Option<&'a Server>, id: &'a str) -> &'a str {
    server.map_or(id, |server| server.channel_around(id))
}

impl Ranking<'_> {
    pub(super) async fn channels(&self) -> Result<Ranked, DbErr> {
        let (now, before) = (
            self.sums(&self.range.keys(), &[By::Channel]),
            self.sums(&self.range.previous_keys(), &[By::Channel]),
        );
        let (now, before) = tokio::try_join!(
            rows::<(String, i64)>(self.db, &now),
            rows::<(String, i64)>(self.db, &before),
        )?;
        let (server, answered) = discord_server(self.guild_id).await;
        let server = (*server).as_ref();
        let (sums, previous) = (folded(server, &now), folded(server, &before));
        let total: i64 = sums.values().sum();
        let mut first: Vec<(&str, i64)> =
            sums.into_iter().filter(|(_, value)| *value > 0).collect();
        first.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        first.truncate(self.listed);

        let kept: HashSet<&str> = first.iter().map(|(id, _)| *id).collect();
        let counted_ids: Vec<&str> = now
            .iter()
            .map(|(id, _)| id.as_str())
            .filter(|id| kept.contains(around(server, id)))
            .collect();
        let of_channel = |id: &str| around(server, id).to_string();
        let curves = self.curves(By::Channel, &counted_ids, of_channel).await?;
        let first_ids = first.iter().map(|(id, _)| *id).collect();
        let mut known = remembered(self.db, self.guild_id, first_ids).await?;
        let items = first
            .iter()
            .map(|(id, value)| {
                let channel = server.and_then(|server| server.channel(id));
                let record = known.remove(*id);
                let kept_name = record.as_ref().map(|record| record.name.clone());
                RankedItem {
                    id: String::from(*id),
                    name: channel.map(|channel| channel.name.clone()).or(kept_name),
                    avatar_url: None,
                    value: *value,
                    previous: previous.get(id).copied().unwrap_or(0),
                    share: share(*value, total).unwrap_or(0.0),
                    spark: self.curve(&curves, id),
                    deleted: channel.is_none(),
                    opened_by: record.filter(|record| record.is_temp_voice).map(|record| {
                        OpenedBy {
                            temp_voice: true,
                            owner_id: record.owner_id,
                            owner_name: record.owner_name,
                        }
                    }),
                }
            })
            .collect();
        Ok((total, previous.values().sum(), items, answered))
    }
}

/// The sums of the channels, those of their threads with them.
fn folded<'a>(server: Option<&'a Server>, sums: &'a [(String, i64)]) -> HashMap<&'a str, i64> {
    let mut folded: HashMap<&str, i64> = HashMap::new();
    for (id, value) in sums {
        *folded.entry(around(server, id)).or_default() += value;
    }
    folded
}
