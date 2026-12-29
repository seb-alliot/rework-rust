//! `POST /clans/rebalance/preview` and `POST /clans/rebalance`: members moved
//! towards the smaller clans. The first changes nothing; the second makes the
//! moves the first one showed, each checked again.
mod activity;
mod departures;
mod launch;
mod records;
mod role_switch;
mod snapshot;

pub use launch::launch;
use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use crate::enter;
use base_web::{request::JsonBody, response::Failure};
use departures::{Mode, Stays};
use guild_core::access::Own;
use snapshot::{ShownMember, Snapshot};

fn refused(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

/// What the page asks for.
struct Asked {
    target_ids: Vec<String>,
    /// The mean size of the clans when it isn't said.
    target_size: Option<usize>,
    /// Members with more points than this never leave.
    protect_above: Option<i64>,
    /// Members kept where they are, by hand.
    excluded_keys: Vec<String>,
    mode: Mode,
    seed: i64,
}

impl Asked {
    /// What isn't as expected counts as not sent.
    fn read(sent: &Value) -> Self {
        let texts = |name: &str| {
            let list = sent.get(name).and_then(Value::as_array);
            let texts = list.into_iter().flatten().filter_map(Value::as_str);
            texts.map(str::to_string).collect()
        };
        let whole = |name: &str| {
            let number = sent.get(name).and_then(Value::as_f64)?;
            (number >= 0.0 && number.fract() == 0.0).then_some(number as i64)
        };
        Self {
            target_ids: texts("targetClanIds"),
            target_size: whole("targetSize").and_then(|size| usize::try_from(size).ok()),
            protect_above: whole("protectAbove"),
            excluded_keys: texts("excludedKeys"),
            mode: Mode::named(sent.get("mode").and_then(Value::as_str)),
            seed: whole("seed").unwrap_or(0),
        }
    }

    /// The clans to fill, among those of the server: at least one of the others has
    /// to give.
    fn targets<'a>(&self, snapshot: &'a Snapshot) -> Result<HashSet<&'a str>, Failure> {
        let known = snapshot.clans.iter().map(|clan| clan.id.as_str());
        let targets: HashSet<&str> = known
            .filter(|id| self.target_ids.iter().any(|target| target == id))
            .collect();
        if targets.is_empty() {
            return Err(refused("api.clan_rebalance_no_target"));
        }
        if targets.len() >= snapshot.clans.len() {
            return Err(refused("api.clan_rebalance_no_giver"));
        }
        Ok(targets)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownClan<'a> {
    id: &'a str,
    name: &'a str,
    before: usize,
    after: usize,
    is_target: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownMove<'a> {
    #[serde(flatten)]
    member: &'a ShownMember,
    to_clan_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Preview<'a> {
    current_season: i32,
    reference_season: Option<i32>,
    default_target_size: usize,
    target_size: usize,
    mode: Mode,
    clans: Vec<ShownClan<'a>>,
    moves: Vec<ShownMove<'a>>,
    excluded_members: Vec<&'a ShownMember>,
    /// How many members stay, for each reason.
    exclusion_counts: HashMap<Stays, usize>,
}

/// `POST /clans/rebalance/preview`.
pub async fn preview(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_configure).await?;
    let asked = Asked::read(&sent);
    let snapshot = snapshot::read(db, &member.guild_id, &data_id, &asked).await?;
    let targets = asked.targets(&snapshot)?;

    let sizes = snapshot.clans.iter();
    let sizes: HashMap<String, usize> = sizes.map(|clan| (clan.id.clone(), clan.members)).collect();
    let everyone = Iterator::sum::<usize>(sizes.values());
    let default_target_size = everyone.div_ceil(Ord::max(1, sizes.len()));
    let target_size = asked
        .target_size
        .filter(|size| *size > 0)
        .unwrap_or(default_target_size);
    let plan = departures::plan(
        sizes,
        &snapshot.candidates,
        &targets,
        target_size,
        asked.mode,
        asked.seed,
    );

    let mut exclusion_counts: HashMap<Stays, usize> = HashMap::new();
    for one in &snapshot.candidates {
        if let Some(stays) = one.stays
            && !targets.contains(one.clan_id.as_str())
        {
            *exclusion_counts.entry(stays).or_default() += 1;
        }
    }
    let shown: HashMap<&str, &ShownMember> = snapshot
        .shown
        .iter()
        .map(|member| (member.key.as_str(), member))
        .collect();
    let moves = plan.moves.into_iter().filter_map(|made| {
        Some(ShownMove {
            member: shown.get(made.key.as_str()).copied()?,
            to_clan_id: made.to_clan_id,
        })
    });
    let moves = moves.collect();
    let excluded = snapshot.candidates.iter().zip(&snapshot.shown);
    let excluded_members = excluded
        .filter(|(one, _)| one.stays == Some(Stays::Excluded))
        .map(|(_, member)| member)
        .collect();
    let clans = snapshot.clans.iter().map(|clan| ShownClan {
        id: &clan.id,
        name: &clan.name,
        before: clan.members,
        after: plan.sizes.get(&clan.id).copied().unwrap_or(clan.members),
        is_target: targets.contains(clan.id.as_str()),
    });
    let clans = clans.collect();
    Ok(Json(Preview {
        current_season: snapshot.season,
        reference_season: snapshot.reference_season,
        default_target_size,
        target_size,
        mode: asked.mode,
        clans,
        moves,
        excluded_members,
        exclusion_counts,
    })
    .into_response())
}
