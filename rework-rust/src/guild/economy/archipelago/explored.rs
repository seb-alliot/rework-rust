//! The last sea of a server, and what its members did there.
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    hexagons::Cell,
    rules::{Size, Theme},
    sea::Sea,
};
use entities_games::{archipelago_kraken_hit as kraken_hit, archipelago_sea};

pub(super) struct Kraken {
    pub(super) lair: Cell,
    /// Hits left to give: none once it was driven away.
    pub(super) left: i64,
    pub(super) total: i64,
}

pub(super) struct Explored {
    pub(super) row: archipelago_sea::Model,
    pub(super) sea: Sea,
    pub(super) discovered: HashSet<Cell>,
    /// The islands whose lighthouse is lit, by rank.
    pub(super) lit: HashSet<usize>,
    pub(super) krakens: Vec<Kraken>,
}

impl Explored {
    /// `None` when no sea was ever opened: reading doesn't open one.
    pub(super) async fn last(db: &ADb, data_id: &str) -> Result<Option<Self>, DbErr> {
        let last = search!(archipelago_sea::Entity => GuildId eq data_id, desc Number)
            .first(db)
            .await?;
        let Some(row) = last else {
            return Ok(None);
        };
        let hits: HashMap<i32, i64> = kraken_hit::Entity::find()
            .select_only()
            .column(kraken_hit::Column::Kraken)
            .column_as(kraken_hit::Column::Id.count(), "hits")
            .filter(kraken_hit::Column::SeaId.eq(row.id.as_str()))
            .group_by(kraken_hit::Column::Kraken)
            .into_tuple::<(i32, i64)>()
            .all(db)
            .await?
            .into_iter()
            .collect();

        let size = Size::named(&row.size).unwrap_or_default();
        let sea = Sea::of(row.seed.cast_unsigned(), size, Theme::named(&row.theme));
        let total = size.rules().kraken_lives;
        let krakens = (0..)
            .zip(&sea.lairs)
            .map(|(rank, lair)| Kraken {
                lair: *lair,
                left: (total - hits.get(&rank).copied().unwrap_or(0)).max(0),
                total,
            })
            .collect();
        let discovered = row.discovered.iter().flatten();
        let lit = row.lit.iter().flatten();
        Ok(Some(Self {
            discovered: discovered.filter_map(|cell| cell.parse().ok()).collect(),
            lit: lit.filter_map(|rank| usize::try_from(*rank).ok()).collect(),
            krakens,
            sea,
            row,
        }))
    }

    /// The krakens keep the end of the sea, even once a lighthouse showed all of it.
    pub(super) fn percent(&self) -> i64 {
        let share = self.discovered.len() as f64 / self.sea.cells.len() as f64;
        let percent = (share * 100.0) as i64;
        if self.krakens.iter().any(|kraken| kraken.left > 0) {
            percent.min(99)
        } else {
            percent
        }
    }

    /// From 0, the camp, to 3, the great harbor.
    pub(super) fn town_stage(&self) -> usize {
        let steps = self.sea.size.rules().town_steps;
        steps
            .iter()
            .filter(|step| self.row.town_gifts >= **step)
            .count()
    }

    /// The gifts the next step of the town takes, `None` for the great harbor.
    pub(super) fn next_town_step(&self) -> Option<i32> {
        let steps = self.sea.size.rules().town_steps;
        steps.into_iter().find(|step| self.row.town_gifts < *step)
    }
}
