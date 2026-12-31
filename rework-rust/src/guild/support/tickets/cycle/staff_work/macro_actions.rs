//! The macros the staff may send in a ticket, and what one does to it besides its text.
// Bot: ticketMacroService.ts.
use runique::{prelude::*, translation::Lang};
use sea_query::ExprTrait;

use crate::{
    cycle::{
        Actor, NotDone,
        ending::{closing, satisfaction_survey},
        finding::home_of,
        limits::panel_types::PanelType,
        said, said_with,
        single_change::change,
        step,
    },
    records::journal,
    setup::settings::TicketSettings,
};
use base_bot::told::{
    business_events::{BusinessEvent, announce},
    live_updates::{self, tell_pages},
};
use base_database::{db::now, server_part::ServerPart};
use base_discord::{
    DiscordError,
    members::roles,
    rights::{permissions::ADMINISTRATOR, reach::BotReach},
    server_content::server,
};
use base_writing::format::without_accents;
use entities_support::{
    ticket::{ActiveModel, Model, TicketStatus},
    ticket_macro as ready,
};

/// The macros one of the staff may send in a ticket.
pub struct Usable {
    /// Those its member's request calls for, then the others; the most used first.
    pub macros: Vec<ready::Model>,
    /// How many the request calls for.
    pub suggested: usize,
}

/// The macros for this ticket and for who has these roles.
// Bot: `listUsableMacros` and `suggestMacros`.
pub async fn usable(db: &ADb, ticket: &Model, role_ids: &[String]) -> Result<Usable, DbErr> {
    let mut macros = search!(ready::Entity =>
        GuildId eq ticket.guild_id.as_str(),
        Enabled eq true,
        desc UsageCount,
        asc Position,
        asc Name,
    )
    .all(db)
    .await?;
    macros.retain(|ready| {
        let types = ready.ticket_type_ids.as_deref().unwrap_or_default();
        let roles = ready.allowed_role_ids.as_deref().unwrap_or_default();
        let is_of_type = ticket
            .ticket_type_id
            .as_ref()
            .is_some_and(|id| types.contains(id));
        (types.is_empty() || is_of_type)
            && (roles.is_empty() || role_ids.iter().any(|id| roles.contains(id)))
    });

    let request = without_accents(&format!("{} {}", ticket.reason, ticket.description));
    let (mut macros, others): (Vec<_>, Vec<_>) = macros.into_iter().partition(|ready| {
        let keywords = ready.keywords.as_deref().unwrap_or_default();
        keywords.iter().any(|keyword| {
            let keyword = without_accents(keyword);
            let keyword = keyword.trim();
            !keyword.is_empty() && request.contains(keyword)
        })
    });
    let suggested = macros.len();
    macros.extend(others);
    Ok(Usable { macros, suggested })
}

/// Does what `chosen` does besides its text, once it is sent; gives what was done, in
/// words. One action that fails doesn't stop the others.
// Bot: `applyMacroActions`, then the end of `postMacroInTicket`.
pub async fn apply(
    engine: &AEngine,
    chosen: &ready::Model,
    mut ticket: Model,
    actor: &Actor<'_>,
) -> Result<Vec<String>, NotDone> {
    let db = &engine.db;
    count_use(db, &chosen.id).await;
    let lang = journal::spoken(engine, home_of(&ticket)).await;
    let mut done = Vec::new();

    if let Some(type_id) = written(chosen.set_ticket_type_id.as_deref()) {
        match retype(db, &ticket, type_id, &lang).await {
            Ok(Some((changed, label))) => {
                ticket = changed;
                tell_pages(&ticket.guild_id, live_updates::TICKETS);
                let updated = BusinessEvent::TicketUpdated(step(&ticket, actor.id));
                announce(&ticket.guild_id, &updated);
                done.push(said_with(
                    &lang,
                    "y3_ticket_macro_retyped",
                    &[("type", &label)],
                ));
            }
            Ok(None) => tracing::warn!(type_id, "type de ticket de la macro introuvable"),
            Err(error) => tracing::error!(%error, "type du ticket non changé par la macro"),
        }
    }

    if let Err(error) = change_roles(chosen, &ticket, &lang, &mut done).await {
        tracing::error!(%error, "rôles de la macro non changés");
    }

    // Last: the others need a ticket still open.
    let was_closed = ticket.status == TicketStatus::Closed;
    let closed = if chosen.close_ticket {
        let closed = closing::close(engine, &ticket.id, actor).await;
        closed.unwrap_or_else(|error| {
            tracing::error!(%error, "ticket non fermé par la macro");
            None
        })
    } else {
        None
    };
    if chosen.request_satisfaction {
        // Bot: the member got the survey twice, closing the ticket sends it too.
        let sent = if closed.is_some() && !was_closed {
            Ok(())
        } else {
            satisfaction_survey::send(db, &ticket).await
        };
        match sent {
            Ok(()) => done.push(said(&lang, "y3_ticket_macro_surveyed")),
            Err(error) => tracing::error!(%error, "enquête de la macro non envoyée"),
        }
    }
    if closed.is_some() {
        done.push(said(&lang, "y3_ticket_macro_closed"));
    }
    Ok(done)
}

/// An identifier of the macro, `None` when it is empty.
fn written(id: Option<&str>) -> Option<&str> {
    id.filter(|id| !id.is_empty())
}

/// Counts a macro just sent. A failure is only logged.
// Bot: `markMacroUsed`.
async fn count_use(db: &ADb, macro_id: &str) {
    let used = ready::Column::UsageCount;
    let counted = ready::Entity::update_many()
        .col_expr(used, Expr::col(used).add(1))
        .col_expr(ready::Column::LastUsedAt, Expr::value(now()))
        .col_expr(ready::Column::UpdatedAt, Expr::value(now()))
        .filter(ready::Column::Id.eq(macro_id))
        .exec(db)
        .await;
    if let Err(error) = counted {
        tracing::warn!(%error, "usage de la macro non compté");
    }
}

/// Gives the ticket the type `type_id` and its name; `None` when the server no longer has
/// the type, or when the ticket changed meanwhile.
// Bot: the name of the former type stayed on the ticket.
async fn retype(
    db: &ADb,
    ticket: &Model,
    type_id: &str,
    lang: &Lang,
) -> Result<Option<(Model, String)>, DbErr> {
    let Some(settings) = TicketSettings::of_server(db, home_of(ticket)).await? else {
        return Ok(None);
    };
    let mut types = PanelType::all(&settings, lang).into_iter();
    let Some(kind) = types.find(|kind| kind.id == type_id) else {
        return Ok(None);
    };
    let retyped = ActiveModel {
        ticket_type_id: Set(Some(kind.id)),
        ticket_type_label: Set(Some(kind.label.clone())),
        ..<ActiveModel as Default>::default()
    };
    let changed = change(db, ticket, retyped).await?;
    Ok(changed.map(|ticket| (ticket, kind.label)))
}

/// Gives and takes the roles of the macro, on the server the ticket was opened on.
async fn change_roles(
    chosen: &ready::Model,
    ticket: &Model,
    lang: &Lang,
    done: &mut Vec<String>,
) -> Result<(), DiscordError> {
    let changes = [
        (written(chosen.add_role_id.as_deref()), true),
        (written(chosen.remove_role_id.as_deref()), false),
    ];
    if changes.iter().all(|(role_id, _)| role_id.is_none()) {
        return Ok(());
    }
    let (guild_id, user_id) = (home_of(ticket), ticket.user_id.as_str());
    if server::member(guild_id, user_id).await?.is_none() {
        return Ok(());
    }
    let reach = BotReach::on(guild_id).await?;
    let server = server::server(guild_id).await?;
    let known = (*server).as_ref();
    let known = known.map_or(&[][..], |server| server.roles.as_slice());
    let reason = said(lang, "y3_ticket_macro_role_reason");
    for (role_id, is_given) in changes {
        let Some(role_id) = role_id else {
            continue;
        };
        let role = known.iter().find(|role| role.id == role_id);
        // Nobody becomes an administrator through a macro.
        let role = role
            .filter(|role| reach.may_give(role_id) && !(is_given && role.grants(ADMINISTRATOR)));
        let Some(role) = role else {
            tracing::warn!(role_id, guild_id, "rôle de la macro absent ou refusé");
            continue;
        };
        let (sign, changed) = if is_given {
            let given = roles::give(guild_id, user_id, role_id, &reason).await;
            ('+', given)
        } else {
            let taken = roles::take(guild_id, user_id, role_id, &reason).await;
            ('-', taken)
        };
        match changed {
            Ok(()) => done.push(format!("{sign}@{}", role.name)),
            Err(error) => tracing::error!(%error, role_id, "rôle de la macro non appliqué"),
        }
    }
    Ok(())
}
