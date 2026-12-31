//! `/excuse`: the excuse of a developer, drawn at random
//! (`apps/bot/src/commands/fun/excuse.ts`).
use runique::prelude::*;

use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::CommandCall,
};
use entities_community_life::developer_excuse::{Column, Entity};

pub async fn find(call: &CommandCall) -> Result<(), Failed> {
    let category = call.text("category");
    // They are only written in French.
    let mut excuses = search!(Entity => Language eq "fr");
    if let Some(category) = category {
        excuses = excuses.filter(Column::Category.eq(category));
    }
    let excuse = excuses.order_by_random().first(&call.engine.db).await?;
    let embed = if let Some(excuse) = excuse {
        let title = said(call.lang, "b2_excuse_found_title");
        embeds::success(call.lang, &title, format!("> {}", excuse.text)).await
    } else {
        let title = said(call.lang, "b2_excuse_none_title");
        let details = match category {
            Some(category) => {
                let values = [("category", category)];
                said_with(call.lang, "b2_excuse_none_category", &values)
            }
            None => said(call.lang, "b2_excuse_none_desc"),
        };
        embeds::failure(call.lang, &title, details).await
    };
    call.answer(&Message::embed(embed)).await
}
