//! `POST /clans/rebalance`: makes the moves of the plan the page showed. The
//! plan isn't worked out again: it would no longer be the one that was read.
use runique::{
    prelude::{serde_json::Value, *},
    translation::tf,
};

use super::{
    Asked, departures::Mode, records::in_open_bets, refused, role_switch::switch, snapshot,
};
use crate::{
    enter,
    group_tasks::{Followed, MEMBER_PAUSE, said},
    record_write,
};
use base_scheduling::background::run_in_background;
use base_web::{request::JsonBody, response::Failure};
use guild_core::{
    access::{InGuild, Own},
    journal,
    language::spoken_on,
};
use guild_progression::clans::{clan_change::move_points, member_points::tell_changed};
use snapshot::{Clan, Snapshot};

/// A move that still holds.
struct Accepted {
    key: String,
    display_name: String,
    user_ids: Vec<String>,
    /// The places of both clans in the snapshot.
    from: usize,
    to: usize,
}

struct SentMove<'a> {
    key: &'a str,
    from: &'a str,
    to: &'a str,
}

fn sent_moves(sent: &Value) -> Vec<SentMove<'_>> {
    let list = sent.get("moves").and_then(Value::as_array);
    let moves = list.into_iter().flatten().filter_map(|made| {
        let text = |name: &str| made.get(name).and_then(Value::as_str);
        Some(SentMove {
            key: text("key")?,
            from: text("fromClanId")?,
            to: text("toClanId")?,
        })
    });
    moves.collect()
}

/// The moves that still hold: a member gone, or whose clan is held by something
/// since, stays.
fn accepted(moves: &[SentMove<'_>], snapshot: &Snapshot, targets: &HashSet<&str>) -> Vec<Accepted> {
    let place = |id: &str| snapshot.clans.iter().position(|clan| clan.id == id);
    let members: HashMap<&str, usize> = snapshot
        .candidates
        .iter()
        .enumerate()
        .map(|(index, one)| (one.key.as_str(), index))
        .collect();
    let mut seen = HashSet::new();
    let mut accepted = Vec::new();
    for made in moves {
        let (Some(index), Some(from), Some(to)) =
            (members.get(made.key), place(made.from), place(made.to))
        else {
            continue;
        };
        let one = &snapshot.candidates[*index];
        let holds = one.clan_id == made.from
            && !targets.contains(made.from)
            && targets.contains(made.to)
            && one.stays.is_none();
        if holds && seen.insert(made.key) {
            accepted.push(Accepted {
                key: one.key.clone(),
                display_name: snapshot.shown[*index].display_name.clone(),
                user_ids: one.user_ids.clone(),
                from,
                to,
            });
        }
    }
    accepted
}

/// What the moves need, once the answer is sent.
struct Moving {
    engine: AEngine,
    member: InGuild,
    data_id: String,
    season: i32,
    clans: Vec<Clan>,
    moves: Vec<Accepted>,
    total: usize,
}

impl Moving {
    /// Whether nothing holds the member any more. The moves last minutes: a bet
    /// joined since would be paid in the clan they left.
    async fn is_free(&self, made: &Accepted) -> bool {
        match in_open_bets(&self.engine.db, &self.data_id).await {
            Ok(betting) => {
                !betting.contains(&made.key) && !made.user_ids.iter().any(|id| betting.contains(id))
            }
            Err(error) => {
                tracing::warn!(%error, "paris ouverts illisibles, membre laissé dans son clan");
                false
            }
        }
    }

    /// Makes every move; gives the names of those who stayed.
    async fn make(&self, task: &mut Followed) -> Vec<&str> {
        let db = &self.engine.db;
        let guild_id = self.member.guild_id.as_str();
        let lang = spoken_on(db, guild_id).await;
        let reason = lang.get("bot.x3_clanrebalance_reason");
        let mut failed = Vec::new();
        let mut processed = 0;
        for made in &self.moves {
            let (from, to) = (&self.clans[made.from], &self.clans[made.to]);
            if !self.is_free(made).await {
                processed += made.user_ids.len();
                task.advance(processed, self.total).await;
                failed.push(made.display_name.as_str());
                continue;
            }
            let mut moved = Vec::new();
            for user_id in &made.user_ids {
                if switch(guild_id, user_id, from, to, &lang, &reason).await {
                    moved.push(user_id);
                }
                processed += 1;
                task.advance(processed, self.total).await;
                tokio::time::sleep(MEMBER_PAUSE).await;
            }
            // The accounts of one member share their points: never in two clans.
            if moved.len() < made.user_ids.len() {
                let reason = lang.get("bot.x3_clanrebalance_cancel_reason");
                for user_id in moved {
                    switch(guild_id, user_id, to, from, &lang, &reason).await;
                }
                failed.push(made.display_name.as_str());
                continue;
            }
            let ids: HashSet<&str> = std::iter::once(made.key.as_str())
                .chain(made.user_ids.iter().map(String::as_str))
                .collect();
            let ids: Vec<&str> = ids.into_iter().collect();
            let followed =
                move_points(db, &self.data_id, &ids, &from.id, &to.id, self.season).await;
            if let Err(error) = followed {
                let user_id = &made.key;
                tracing::error!(%error, guild_id, user_id, "points de clan restés dans l'ancien clan");
            }
        }
        failed
    }

    async fn run(self, mut task: Followed) {
        let failed = self.make(&mut task).await;
        let moved = self.moves.len() - failed.len();
        let mut details = format!(
            "{moved} membre(s) déplacé(s) vers les nouveaux clans, {} échec(s).",
            failed.len()
        );
        if !failed.is_empty() {
            details.push_str(&format!(" Restés dans leur clan : {}.", failed.join(", ")));
        }
        let action = "Rééquilibrage des clans terminé";
        journal::note_by_hand(&self.engine.db, &self.member, "Clans", action, &details).await;
        task.end().await;
        tell_changed(&self.engine, &self.member.guild_id).await;
    }
}

fn launch_details(moves: &[Accepted], rejected: usize, asked: &Asked, plan: &Snapshot) -> String {
    let mut names: Vec<&str> = Vec::new();
    for made in moves {
        let name = plan.clans[made.to].name.as_str();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let first = match asked.mode {
        Mode::LeastActive => "les moins actifs d'abord",
        Mode::MostActive => "les plus actifs d'abord",
        Mode::Random => "tirés au sort",
    };
    let judged = match (asked.mode, plan.reference_season) {
        (Mode::Random, _) => ".".to_string(),
        (_, Some(season)) => format!(", jugés sur la saison {season}."),
        (_, None) => ", jugés sur la saison en cours.".to_string(),
    };
    let mut details = format!(
        "{} membre(s) vers {}, {first}{judged}",
        moves.len(),
        names.join(", ")
    );
    if rejected > 0 {
        details.push_str(&format!(
            " {rejected} transfert(s) écarté(s) car plus valables."
        ));
    }
    details
}

/// `POST /clans/rebalance`.
pub async fn launch(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_configure).await?;
    let mut task = Followed::start(&engine, &member.guild_id, "rebalance").await?;
    let moves = sent_moves(&sent);
    if moves.is_empty() {
        return Err(refused("api.clan_rebalance_no_move"));
    }
    // Those kept by hand are already missing from the moves.
    let asked = Asked {
        excluded_keys: Vec::new(),
        ..Asked::read(&sent)
    };
    let snapshot = snapshot::read(db, &member.guild_id, &data_id, &asked).await?;
    let kept = accepted(&moves, &snapshot, &asked.targets(&snapshot)?);
    if kept.is_empty() {
        return Err(refused("api.clan_rebalance_moves_outdated"));
    }
    let (count, rejected) = (kept.len(), moves.len() - kept.len());
    let details = launch_details(&kept, rejected, &asked, &snapshot);
    let total = Iterator::sum(kept.iter().map(|made| made.user_ids.len()));
    task.advance(0, total).await;

    let moving = Moving {
        engine: engine.clone(),
        member: member.clone(),
        data_id,
        season: snapshot.season,
        clans: snapshot.clans,
        moves: kept,
        total,
    };
    run_in_background("rééquilibrage des clans", async move {
        moving.run(task).await;
        Ok::<_, DbErr>(())
    });

    let action = "Lancement du rééquilibrage des clans";
    record_write(&engine, &member, action, &details).await;
    let message = if rejected > 0 {
        tf("api.clan_rebalance_started_partly", &[count, rejected])
    } else {
        tf("api.clan_rebalance_started", &[count])
    };
    Ok(said(message))
}
