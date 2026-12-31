//! The events on Discord: the answers to a quiz, the flags of a hunt, who signs up and
//! their teams, the calendars and the eggs, the questions of the day, and what is due
//! every minute. What the dashboard shares is in `guild_events`, `guild_custom_forms` and
//! `guild_daily_questions`.
mod daily_questions;
mod flag_hunt;
mod publications;
mod quiz;
mod seasons;
mod sign_up;

use runique::prelude::*;
use twilight_model::gateway::{Intents, event::EventType};

use base_database::{data_server::data_server_of, db::read_column};
use base_discord::requests::messages::Message;
use base_scheduling::time_zones::zone_of;
use discord_shared::{
    checks::failures::Failed,
    module::{Command, Component, CustomId, Listener, Module, SentForm, Task},
    sending::calls::Call,
};
use entities_community_life::event;
use entities_servers::guild;

const EVENTS: &str = "events";

// What follows each is the identifier of an event, unless it is said otherwise.
/// The question, then the place of the answer.
const QUIZ_ANSWER: &str = "event-quiz-answer:";
/// The question.
const QUIZ_MENU: &str = "event-quiz-select:";
/// Then the page, from 0.
const RESULT_PAGE: &str = "event-result-page:";
const RESULT_LIST: &str = "event-result-back";
const RESULT_MENU: &str = "event-result-select";
const STATISTICS: &str = "event-stats:";
const SEND_FLAG: &str = "event-ctf-submit-flag-btn:";
const FLAG_FORM: &str = "modal:event-ctf-submit-flag:";
const PROGRESS: &str = "event-ctf-progress-btn:";
const RANKING: &str = "event-ctf-leaderboard-btn:";
const SIGN_UP: &str = "event-custom-register:";
const LEAVE: &str = "event-custom-unregister:";
/// `yes` or `no`, then the team.
const INVITATION: &str = "event-team-invite:";
const PICK_MATES: &str = "event-team-pick:";
const TOURNAMENT_TEAM: &str = "tournament-team-modal:";
/// The form, then the event; `none` for the one there isn't.
const ANSWERED_FORM: &str = "custom-form-modal:";
const CALENDAR: &str = "season_advent:";
/// The egg.
const EGG: &str = "season_egg:";
/// What to do, then the question or the series.
const QUESTION: &str = "qotd:";
const QUESTION_FORM: &str = "modal:qotd:";

const EVERY_MINUTE: &str = "* * * * *";

pub static MODULE: Module = Module {
    commands: &[
        Command::typed("event", |call| Box::pin(quiz::results::command(call))),
        Command::typed("ctf", |call| Box::pin(flag_hunt::claim(call))),
    ],
    registered_prefixes: &[QUESTION, QUESTION_FORM],
    components: &[
        Component::button(CustomId::StartsWith(QUIZ_ANSWER), |call| {
            Box::pin(quiz::answer_by_button(call))
        }),
        Component::menu(CustomId::StartsWith(QUIZ_MENU), |call| {
            Box::pin(quiz::answer_by_menu(call))
        }),
        Component::button(CustomId::StartsWith(RESULT_PAGE), |call| {
            Box::pin(quiz::results::turn_page(call))
        }),
        Component::button(CustomId::Is(RESULT_LIST), |call| {
            Box::pin(quiz::results::back_to_list(call))
        }),
        Component::menu(CustomId::Is(RESULT_MENU), |call| {
            Box::pin(quiz::results::choose(call))
        }),
        Component::button(CustomId::StartsWith(STATISTICS), |call| {
            Box::pin(quiz::statistics::show(call))
        }),
        Component::button(CustomId::StartsWith(SEND_FLAG), |call| {
            Box::pin(flag_hunt::open_form(call))
        }),
        Component::button(CustomId::StartsWith(PROGRESS), |call| {
            Box::pin(flag_hunt::standings::progress(call))
        }),
        Component::button(CustomId::StartsWith(RANKING), |call| {
            Box::pin(flag_hunt::standings::ranking(call))
        }),
        Component::button(CustomId::StartsWith(SIGN_UP), |call| {
            Box::pin(sign_up::start(call))
        }),
        Component::button(CustomId::StartsWith(LEAVE), |call| {
            Box::pin(sign_up::leave(call))
        }),
        Component::button(CustomId::StartsWith(INVITATION), |call| {
            Box::pin(sign_up::teams::answer_invitation(call))
        }),
        Component::menu(CustomId::StartsWith(PICK_MATES), |call| {
            Box::pin(sign_up::teams::pick_mates(call))
        }),
        Component::button(CustomId::StartsWith(CALENDAR), |call| {
            Box::pin(seasons::calendar::open_day(call))
        }),
        Component::button(CustomId::StartsWith(EGG), |call| {
            Box::pin(seasons::eggs::pick_up(call))
        }),
        Component::button(CustomId::StartsWith(QUESTION), |call| {
            Box::pin(daily_questions::answers::press(call))
        }),
    ],
    forms: &[
        SentForm::new(CustomId::StartsWith(FLAG_FORM), |call| {
            Box::pin(flag_hunt::take_form(call))
        }),
        SentForm::new(CustomId::StartsWith(TOURNAMENT_TEAM), |call| {
            Box::pin(sign_up::tournament::take_team(call))
        }),
        SentForm::new(CustomId::StartsWith(ANSWERED_FORM), |call| {
            Box::pin(sign_up::take_form(call))
        }),
        SentForm::new(CustomId::StartsWith(QUESTION_FORM), |call| {
            Box::pin(daily_questions::answers::take_form(call))
        }),
    ],
    listeners: &[
        Listener::to(&[EventType::MemberAdd], Intents::GUILD_MEMBERS, |heard| {
            Box::pin(publications::member_arrived(heard))
        })
        .even_when_off(),
    ],
    tasks: &[
        Task {
            name: "scheduled-events",
            times: EVERY_MINUTE,
            run: |engine| Box::pin(publications::publish_due(engine)),
        },
        Task {
            name: "custom-event-reminders",
            times: EVERY_MINUTE,
            run: |engine| Box::pin(sign_up::reminders::send_due(engine)),
        },
        Task {
            name: "seasonal-events-cycle",
            times: EVERY_MINUTE,
            run: |engine| Box::pin(seasons::cycle::run(engine)),
        },
        Task {
            name: "daily-questions",
            times: EVERY_MINUTE,
            run: |engine| Box::pin(daily_questions::run(engine)),
        },
        Task {
            name: "form-closure-cycle",
            times: EVERY_MINUTE,
            run: |engine| {
                Box::pin(async move {
                    Ok(guild_custom_forms::closure::close_expired(&engine.db).await?)
                })
            },
        },
    ],
    ..Module::of(Some(EVENTS))
};

/// The event `id`, when it is one of the server.
async fn event_of(db: &ADb, guild_id: &str, id: &str) -> Result<Option<event::Model>, DbErr> {
    let data_id = data_server_of(db, guild_id, event::Entity).await;
    search!(event::Entity => Id eq id, GuildId eq data_id)
        .first(db)
        .await
}

/// What the name of a button holds after its `prefix`.
fn after<'a>(custom_id: &'a str, prefix: &str) -> &'a str {
    custom_id.strip_prefix(prefix).unwrap_or_default()
}

async fn tell(call: &Call, text: impl Into<String>) -> Result<(), Failed> {
    call.answer_privately(&Message::text(text)).await
}

/// Where the clock of the server is.
async fn zone(db: &ADb, guild_id: &str) -> Result<runique::chrono_tz::Tz, DbErr> {
    let owner = data_server_of(db, guild_id, guild::Entity).await;
    let key = (guild::Column::Id, owner.as_str());
    let saved = read_column::<guild::Entity, String>(db, guild::Column::Timezone, key).await?;
    Ok(zone_of(saved.as_deref()))
}

fn mention(user_id: &str) -> String {
    format!("<@{user_id}>")
}
