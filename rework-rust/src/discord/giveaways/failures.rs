//! What `guild_giveaways` couldn't do, as the bot tells it.
use runique::prelude::DbErr;

use base_discord::Refusal;
use base_web::response::Failure;
use discord_shared::failures::Failed;

pub fn failed(failure: Failure) -> Failed {
    match failure {
        Failure::Db(error) => error.into(),
        Failure::Discord(error) => Refusal::from(error).into(),
        // Nothing the member could do: it goes to the logs, and they are told that
        // something went wrong.
        Failure::Refused(status, why) => DbErr::Custom(format!("{status} : {why}")).into(),
    }
}
