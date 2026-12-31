//! The home page opened by a member: what it reads of the server.
use runique::{
    chrono_tz::Tz,
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
};

use super::{Asked, blocks, layout, studio::summary};
use crate::{
    blocks::{Block, Sources},
    home_blocks::todo_list::{HomeTasks, PutAside, Todo},
    layout::Item,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame::{self, Overview, Shell},
    visit::member_visit::Visit,
};
use guild_home::tasks as waiting;
use guild_preferences as preferences;
use tools::answers::route_answers::read_answer;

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
        let from = self.sources(engine, visit, asked);
        // On the heap: with every block of the page in it, it is the largest.
        Box::pin(blocks::load(&from, &items)).await
    }

    /// The same as the page opens: the script asks for those that take time. All of them
    /// come at once when a whole ranking is asked for, which one of them opens.
    pub(super) async fn first_blocks(
        &self,
        engine: &AEngine,
        visit: &Visit,
        asked: &Asked,
        mut items: Vec<Item>,
    ) -> Result<Vec<Block>, Failure> {
        if asked.all.is_some() {
            return self.blocks(engine, visit, asked, items).await;
        }
        items.retain(|item| self.is_open(visit, item.id));
        let from = self.sources(engine, visit, asked);
        Box::pin(blocks::load_first(&from, &items)).await
    }

    fn sources<'a>(
        &'a self,
        engine: &'a AEngine,
        visit: &'a Visit,
        asked: &'a Asked,
    ) -> Sources<'a> {
        Sources {
            engine,
            visit,
            state: &self.state,
            zone: &self.zone,
            asked,
            unread: self.unread(),
        }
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
