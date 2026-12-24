//! The home page opened by a member: what it reads of the server.
use chrono_tz::Tz;
use runique::prelude::{
    serde_json::{self, Value, json},
    *,
};

use super::{Asked, blocks, layout, studio::summary};
use crate::{
    blocks::{Block, Sources},
    home_blocks::todo_list::{HomeTasks, PutAside, Todo},
    layout::Item,
};
use base::common::web::response::Failure;
use guild_home::tasks as waiting;
use guild_preferences as preferences;
use pages_core::dashboard::{
    layout::page_frame::{self, Overview, Shell},
    shared::{answers::route_answers::read_answer, page::member_visit::Visit},
};

/// What every answer of the page is made from.
pub(super) struct Opened {
    pub(super) shell: Shell,
    pub(super) state: Overview,
    pub(super) zone: Tz,
}

impl Opened {
    /// `None` for a server the database doesn't know.
    pub(super) async fn read(engine: &AEngine, visit: &Visit) -> Result<Option<Self>, Failure> {
        let (shell, zone) = tokio::join!(
            page_frame::load(engine, &visit.member, "/"),
            visit.timezone(engine),
        );
        let zone = zone?;
        Ok(shell?.map(|(shell, state)| Self { shell, state, zone }))
    }

    /// The notifications left to read.
    pub(super) fn unread(&self) -> i64 {
        self.shell.unread.values().sum()
    }

    pub(super) fn is_open(&self, visit: &Visit, id: &str) -> bool {
        let manages = visit.member.access.can_manage_settings();
        layout::module_of(id).is_some_and(|module| module.is_open_to(manages, &self.state))
    }

    /// `items` with what they show, without those the member may not see.
    pub(super) async fn blocks(
        &self,
        engine: &AEngine,
        visit: &Visit,
        asked: &Asked,
        mut items: Vec<Item>,
    ) -> Result<Vec<Block>, Failure> {
        items.retain(|item| self.is_open(visit, item.id));
        let from = Sources {
            engine,
            visit,
            state: &self.state,
            zone: &self.zone,
            asked,
            unread: self.unread(),
        };
        // On the heap: with every block of the page in it, it is the largest.
        Box::pin(blocks::load(&from, &items)).await
    }

    /// What there is to do, and the sentence that counts it.
    pub(super) async fn waiting(
        &self,
        engine: &AEngine,
        visit: &Visit,
        mut aside: PutAside,
    ) -> (Option<Todo>, String) {
        let tasks = read_answer::<HomeTasks>(waiting::read(visit.engine(), visit.member.clone()));
        let todo = match tasks.await {
            Some(tasks) => {
                if aside.prune(&tasks) {
                    forget_snoozes(engine, visit, &tasks).await;
                }
                Some(Todo::of(tasks, &aside, visit.guild_id()))
            }
            None => None,
        };
        let summary = summary(todo.as_ref(), self.unread(), &self.state.guild_name);
        (todo, summary)
    }
}

/// Nothing is said when it fails: the next visit does it again.
async fn forget_snoozes(engine: &AEngine, visit: &Visit, tasks: &HomeTasks) {
    let user_id = &visit.member.session.user_id;
    let forget = |saved: Value| {
        let mut aside: PutAside = serde_json::from_value(saved).unwrap_or_default();
        aside.prune(tasks);
        json!(aside)
    };
    let written = preferences::change_home_todo(engine, visit.guild_id(), user_id, forget).await;
    if let Err(error) = written {
        tracing::warn!(%error, "sujets de l'accueil non rétablis");
    }
}
