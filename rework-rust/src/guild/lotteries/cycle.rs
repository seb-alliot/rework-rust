//! What happens to the lotteries every minute.
// Bot: lotteryService.ts, `runLotteryCycle`.
use std::pin::Pin;

use runique::prelude::*;

use super::{LOTTERY, drawing, prize_payout};
use guild_progression::is_running;

/// The rows read at once, and those of them handled: the rest has its turn a minute later.
/// More are read, as some are of another bot, or of a server where the module is off.
const READ_AT_ONCE: u64 = 500;
const DRAWN_AT_ONCE: usize = 10;
const GIVEN_AT_ONCE: usize = 50;

/// Whether the lotteries of a server are for this bot, which is still in it.
pub type IsOurs = for<'a> fn(&'a str) -> Pin<Box<dyn Future<Output = bool> + Send + 'a>>;

/// The servers met during a pass, and whether their lotteries go on.
struct Servers<'a> {
    db: &'a ADb,
    is_ours: IsOurs,
    known: HashMap<String, bool>,
}

impl Servers<'_> {
    /// A server that turned the module off, or the bot out, keeps its lotteries open until
    /// it is back.
    async fn go_on(&mut self, guild_id: &str) -> bool {
        if let Some(goes_on) = self.known.get(guild_id) {
            return *goes_on;
        }
        let goes_on = (self.is_ours)(guild_id).await && self.is_on(guild_id).await;
        self.known.insert(guild_id.to_string(), goes_on);
        goes_on
    }

    async fn is_on(&self, guild_id: &str) -> bool {
        let is_on = is_running(self.db, guild_id, LOTTERY).await;
        is_on.unwrap_or_else(|error| {
            tracing::error!(%error, guild_id, "module des loteries illisible");
            false
        })
    }
}

/// Draws the lotteries whose time has come, then tries again the prizes that wait, on the
/// servers `is_ours`. One that fails doesn't hold back the others.
pub async fn run_cycle(db: &ADb, is_ours: IsOurs) {
    let mut servers = Servers {
        db,
        is_ours,
        known: HashMap::new(),
    };
    if let Err(error) = draw_due(db, &mut servers).await {
        tracing::error!(%error, "loteries à tirer illisibles");
    }
    if let Err(error) = give_late(db, &mut servers).await {
        tracing::error!(%error, "lots de loterie en attente illisibles");
    }
}

async fn draw_due(db: &ADb, servers: &mut Servers<'_>) -> Result<(), DbErr> {
    let mut left = DRAWN_AT_ONCE;
    for lottery in drawing::due(db, READ_AT_ONCE).await? {
        if left == 0 {
            break;
        }
        if !servers.go_on(&lottery.guild_id).await {
            continue;
        }
        left -= 1;
        if let Err(failure) = drawing::draw_due(db, &lottery).await {
            tracing::error!(?failure, lottery = %lottery.id, "loterie non tirée");
        }
    }
    Ok(())
}

async fn give_late(db: &ADb, servers: &mut Servers<'_>) -> Result<(), DbErr> {
    let mut left = GIVEN_AT_ONCE;
    for winner in prize_payout::late(db, READ_AT_ONCE).await? {
        if left == 0 {
            break;
        }
        if !servers.go_on(&winner.guild_id).await {
            continue;
        }
        left -= 1;
        if let Err(error) = prize_payout::settle(db, &winner).await {
            tracing::error!(%error, winner = %winner.id, "remise d'un lot non enregistrée");
        }
    }
    Ok(())
}
