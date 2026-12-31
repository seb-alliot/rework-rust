//! What a server knows of somebody: `/profile` for any member, `/profil` for the staff.
mod member;
mod staff;

use runique::prelude::*;

use base_database::data_server::data_server_of;
use base_discord::{requests::messages::Message, server_content::emojis::Emojis};
use discord_shared::{
    checks::failures::Failed,
    language::said,
    module::{Command, Module},
    sending::calls::CommandCall,
};
use entities_team::staff_member;
use guild_staff_file::line_named;

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("profile", |call| Box::pin(member::show(call))),
        Command::typed("profil", |call| Box::pin(staff::show(call))),
    ],
    ..Module::of(None)
};

async fn is_in_staff(db: &ADb, guild_id: &str, user_id: &str) -> Result<bool, DbErr> {
    let data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    Ok(line_named(db, &data_id, user_id).await?.is_some())
}

/// Says that the command is for servers, with the text `name`.
async fn refuse_outside_servers(call: &CommandCall, name: &str) -> Result<(), Failed> {
    call.answer_privately(&refusal(&said(call.lang, name)).await)
        .await
}

async fn refusal(why: &str) -> Message {
    let cross = Emojis::of_discord().await.draw(":error:");
    Message::text(format!("{cross} {why}"))
}
