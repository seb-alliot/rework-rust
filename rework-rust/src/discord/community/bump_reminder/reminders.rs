//! Every minute: the servers that can be bumped again are told, once per bump.
use runique::{prelude::*, translation::Lang};

use super::{BUMP_REMINDER, ping_choice, providers};
use base_database::db::now;
use base_discord::{
    Refusal,
    requests::messages::{self, Mentions, Message, components::Component},
    server_content::channels,
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::PRIMARY,
    sending::deliver_once::Delivery,
    server::servers,
};
use entities_progression::bump_state::{Column, Entity, Model};
use guild_core::language::spoken_on;

pub async fn send_due(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let now = now();
    let due = search!(Entity => Reminded eq false, NextBumpAt lte now)
        .all(db)
        .await?;
    for state in &due {
        let guild_id = state.guild_id.as_str();
        if !servers::is_still_served(guild_id).await {
            continue;
        }
        match servers::runs(engine, guild_id, BUMP_REMINDER).await {
            Ok(true) => {}
            // Turned on again, the module doesn't send what it missed.
            Ok(false) => {
                mark(db, state, true).await?;
                continue;
            }
            Err(error) => {
                tracing::warn!(%error, guild_id, "modules illisibles, rappel de bump remis");
                continue;
            }
        }
        let label = format!("rappel {} de {guild_id}", state.provider_label);
        let delivery = Delivery {
            label: &label,
            due_at: state.next_bump_at,
            now,
        };
        let release = async { mark(db, state, false).await.map(|_| ()) };
        delivery
            .make(mark(db, state, true), send(db, state), release)
            .await;
    }
    Ok(())
}

/// `false` when it was so already, or when a new bump came meanwhile: it has its own
/// reminder.
async fn mark(db: &ADb, state: &Model, is_reminded: bool) -> Result<bool, DbErr> {
    let marked = Entity::update_many()
        .col_expr(Column::Reminded, Expr::value(is_reminded))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::GuildId.eq(state.guild_id.as_str()))
        .filter(Column::Provider.eq(state.provider.as_str()))
        .filter(Column::NextBumpAt.eq(state.next_bump_at))
        .filter(Column::Reminded.eq(!is_reminded))
        .exec(db)
        .await?;
    Ok(marked.rows_affected > 0)
}

async fn send(db: &ADb, state: &Model) -> Result<(), Failed> {
    let guild_id = state.guild_id.as_str();
    let found = channels::to_write_in(guild_id, &state.last_channel_id).await;
    let Some(channel) = found.map_err(Refusal::from)? else {
        return Err(Failed::Undelivered(
            "salon du dernier bump introuvable ou fermé au bot",
        ));
    };
    let lang = spoken_on(db, guild_id).await;
    // Read now and not at the bump: a refusal given between the two counts already.
    let mentions = match &state.last_bump_user_id {
        Some(user_id) if ping_choice::accepts(db, guild_id, user_id).await => {
            Mentions::of_member(user_id)
        }
        _ => Mentions::Closed,
    };
    let refusal = ping_choice::shown_to_refuse(guild_id, lang).await;
    let hint = said_with(lang, "y6_bump_opt_out_hint", &[("command", &refusal)]);
    let parts = vec![panel(state, lang), Component::text(hint)];
    let message = Message::components(parts).notifying(mentions);
    messages::post_or_why(&channel.id, &message).await?;
    Ok(())
}

fn panel(state: &Model, lang: Lang) -> Component {
    let command = providers::with_key(&state.provider)
        .and_then(|provider| provider.command_id)
        .map_or_else(|| "`/bump`".to_string(), |id| format!("</bump:{id}>"));
    let mut lines = vec![
        said_with(
            lang,
            "y6_bump_ready",
            &[("provider", &state.provider_label)],
        ),
        said_with(lang, "y6_bump_command", &[("command", &command)]),
    ];
    // Named either way; whether they are notified is said apart.
    if let Some(user_id) = &state.last_bump_user_id {
        let user = format!("<@{user_id}>");
        lines.push(said_with(lang, "y6_bump_last_by", &[("user", &user)]));
    }
    let since = format!("<t:{}:R>", state.next_bump_at.and_utc().timestamp());
    let since = said_with(lang, "y6_bump_available_since", &[("since", &since)]);
    Component::container(
        Some(PRIMARY),
        vec![
            Component::text(format!("### {}", said(lang, "y6_bump_title"))),
            Component::text(lines.join("\n")),
            Component::separator(false),
            Component::text(format!("-# {since}")),
        ],
    )
}
