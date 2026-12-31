//! The scam pictures the bot comes with: a server is protected as soon as it has the bot.
// Bot: scamDatasetService.ts, `seedVisionCatalog`; scripts/build-vision-seed.ts writes them.
use runique::{prelude::*, tokio::sync::OnceCell};
use sea_query::OnConflict;

use crate::content::vision::BLOCKED;
use base_database::db::now;
use entities_protection::scam_image_hash as image;

const PICTURES: &str = include_str!("../seed.json");

#[derive(Deserialize)]
struct Seed {
    #[serde(rename = "h")]
    sha256: String,
    #[serde(rename = "f")]
    fingerprint: String,
    /// Where it was found.
    #[serde(rename = "s")]
    found_in: String,
}

/// Adds those the catalogue doesn't have, once while the bot runs. One the staff of the bot
/// doesn't want is to be allowed, not removed: it would come back.
pub(in crate::content::vision) async fn plant_once(db: &ADb) {
    static PLANTED: OnceCell<()> = OnceCell::const_new();

    let planted = PLANTED.get_or_init(|| async {
        match plant(db).await {
            Ok(0) => {}
            Ok(count) => tracing::info!(count, "images d'arnaque livrées avec le bot ajoutées"),
            Err(error) => {
                tracing::error!(%error, "images d'arnaque livrées avec le bot non ajoutées");
            }
        }
    });
    planted.await;
}

async fn plant(db: &ADb) -> Result<u64, DbErr> {
    let seeds: Vec<Seed> =
        serde_json::from_str(PICTURES).map_err(|error| DbErr::Custom(error.to_string()))?;
    let known: HashSet<String> = image::Entity::find()
        .select_only()
        .column(image::Column::Hash)
        .filter(image::Column::GuildId.is_null())
        .into_tuple::<String>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    let missing = seeds
        .into_iter()
        .filter(|seed| !known.contains(&seed.sha256));
    let missing: Vec<_> = missing
        .map(|seed| image::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(None),
            hash: Set(seed.sha256),
            fingerprint: Set(Some(seed.fingerprint)),
            filename: Set(Some(seed.found_in)),
            source: Set("SEED".to_string()),
            status: Set(BLOCKED.to_string()),
            hits: Set(0),
            created_at: Set(now()),
            ..Default::default()
        })
        .collect();
    if missing.is_empty() {
        return Ok(0);
    }
    image::Entity::insert_many(missing)
        .on_conflict(OnConflict::new().do_nothing().to_owned())
        .exec_without_returning(db)
        .await
}
