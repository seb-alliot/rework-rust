//! The stickers Discord gives to everyone. The list is read once a day, and only for a
//! sticker that isn't of its server.
use runique::prelude::*;

use base_discord::requests::{api::as_bot, recent::Recent};

const KEPT: Duration = Duration::from_secs(24 * 3600);
/// They hardly change: an old list serves while Discord doesn't answer.
const STALE: Duration = Duration::from_secs(30 * 24 * 3600);

static OFFICIAL: LazyLock<Recent<HashSet<String>>> = LazyLock::new(|| Recent::new(KEPT, STALE));

#[derive(Deserialize)]
struct Packs {
    sticker_packs: Vec<Pack>,
}

#[derive(Deserialize)]
struct Pack {
    stickers: Vec<Sticker>,
}

#[derive(Deserialize)]
struct Sticker {
    id: String,
}

/// `false` too while the list can't be read.
pub async fn is_official(sticker_id: &str) -> bool {
    let list = OFFICIAL.get("all", false, async {
        let packs: Packs = as_bot("/sticker-packs").await?;
        let stickers = packs
            .sticker_packs
            .into_iter()
            .flat_map(|pack| pack.stickers);
        Ok(stickers.map(|sticker| sticker.id).collect())
    });
    match list.await {
        Ok(official) => official.contains(sticker_id),
        Err(error) => {
            tracing::warn!(%error, "liste des autocollants de Discord indisponible");
            false
        }
    }
}
