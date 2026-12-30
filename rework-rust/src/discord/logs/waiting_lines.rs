//! Lines of a table that wait in memory to be written together: a busy channel would
//! otherwise cost a query per message. What the database can't take now is tried again.
use std::{
    collections::VecDeque,
    mem,
    sync::{Mutex, MutexGuard, PoisonError},
};

use runique::{
    prelude::*,
    sea_orm::SqlErr,
    tokio::sync::{Mutex as Turn, Notify},
};
use sea_query::OnConflict;

/// Past it, the oldest are lost.
const MOST_KEPT: usize = 5_000;
const PAUSE_AFTER_FAILURE: Duration = Duration::from_secs(1);

struct Waiting<A> {
    lines: VecDeque<A>,
    /// How many were lost since it was last told.
    lost: usize,
    /// Somebody is already waiting to write them.
    is_awaited: bool,
}

pub struct WaitingLines<A> {
    waiting: Mutex<Waiting<A>>,
    /// One writer at a time: a change made after it finds the lines written.
    turn: Turn<()>,
    is_enough: Notify,
    at_once: usize,
    longest_wait: Duration,
    /// What tells a line already there.
    already_there: fn() -> OnConflict,
    on_written: fn(&[A]),
}

impl<A: ActiveModelTrait + Send + 'static> WaitingLines<A> {
    pub fn new(
        at_once: usize,
        longest_wait: Duration,
        already_there: fn() -> OnConflict,
        on_written: fn(&[A]),
    ) -> Self {
        Self {
            waiting: Mutex::new(Waiting {
                lines: VecDeque::new(),
                lost: 0,
                is_awaited: false,
            }),
            turn: Turn::new(()),
            is_enough: Notify::new(),
            at_once,
            longest_wait,
            already_there,
            on_written,
        }
    }

    fn waiting(&self) -> MutexGuard<'_, Waiting<A>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn add(&'static self, db: &ADb, line: A) {
        let (was_awaited, is_enough) = {
            let mut waiting = self.waiting();
            waiting.lines.push_back(line);
            waiting.drop_oldest();
            let was_awaited = mem::replace(&mut waiting.is_awaited, true);
            (was_awaited, waiting.lines.len() >= self.at_once)
        };
        if !was_awaited {
            let db = db.clone();
            tokio::spawn(async move { self.write_in_time(&db).await });
        }
        if is_enough {
            self.is_enough.notify_one();
        }
    }

    async fn write_in_time(&self, db: &ADb) {
        // On time, or as soon as enough of them wait.
        let _ = tokio::time::timeout(self.longest_wait, self.is_enough.notified()).await;
        loop {
            self.write(db).await;
            {
                let mut waiting = self.waiting();
                if waiting.lines.is_empty() {
                    waiting.is_awaited = false;
                    return;
                }
            }
            tokio::time::sleep(PAUSE_AFTER_FAILURE).await;
        }
    }

    /// Writes all that waits, now.
    pub async fn write(&self, db: &ADb) {
        let _turn = self.turn.lock().await;
        loop {
            let part = self.next_part();
            if part.is_empty() {
                return;
            }
            let written = self.insert(db, part.clone()).await;
            let left = match written {
                Ok(()) => {
                    (self.on_written)(&part);
                    continue;
                }
                Err(error) if is_of_a_server_gone(&error) => self.write_one_by_one(db, part).await,
                Err(error) => {
                    tracing::error!(%error, lines = part.len(), "journaux non enregistrés, nouvel essai à venir");
                    part
                }
            };
            if !left.is_empty() {
                self.put_back(left);
                return;
            }
        }
    }

    fn next_part(&self) -> Vec<A> {
        let mut waiting = self.waiting();
        let lost = mem::take(&mut waiting.lost);
        if lost > 0 {
            tracing::warn!(
                lost,
                "trop de journaux en attente, les plus anciens sont perdus"
            );
        }
        let many = Ord::min(waiting.lines.len(), self.at_once);
        waiting.lines.drain(..many).collect()
    }

    /// Erased meanwhile, a server has all the lines written with its own refused. Gives
    /// those the database couldn't take.
    async fn write_one_by_one(&self, db: &ADb, lines: Vec<A>) -> Vec<A> {
        let mut lines = lines.into_iter();
        while let Some(line) = lines.next() {
            match self.insert(db, vec![line.clone()]).await {
                Ok(()) => (self.on_written)(&[line]),
                Err(error) if is_of_a_server_gone(&error) => {}
                Err(error) => {
                    tracing::error!(%error, "journaux non enregistrés, nouvel essai à venir");
                    return std::iter::once(line).chain(lines).collect();
                }
            }
        }
        Vec::new()
    }

    async fn insert(&self, db: &ADb, lines: Vec<A>) -> Result<(), DbErr> {
        A::Entity::insert_many(lines)
            .on_conflict((self.already_there)())
            .exec_without_returning(db)
            .await?;
        Ok(())
    }

    fn put_back(&self, lines: Vec<A>) {
        let mut waiting = self.waiting();
        for line in lines.into_iter().rev() {
            waiting.lines.push_front(line);
        }
        waiting.drop_oldest();
    }
}

impl<A> Waiting<A> {
    fn drop_oldest(&mut self) {
        let extra = self.lines.len().saturating_sub(MOST_KEPT);
        self.lines.drain(..extra);
        self.lost += extra;
    }
}

fn is_of_a_server_gone(error: &DbErr) -> bool {
    matches!(
        error.sql_err(),
        Some(SqlErr::ForeignKeyConstraintViolation(_))
    )
}
