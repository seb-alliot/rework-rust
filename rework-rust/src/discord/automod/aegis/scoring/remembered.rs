//! What was found of the last texts, by name: the oldest goes for a new one.
use std::{collections::VecDeque, time::Instant};

use runique::prelude::{Duration, HashMap};

pub struct Remembered<T> {
    found: HashMap<String, (T, Instant)>,
    /// The names, the oldest first.
    order: VecDeque<String>,
    most: usize,
    /// `None` for good.
    fresh_for: Option<Duration>,
}

impl<T: Clone> Remembered<T> {
    pub fn new(most: usize, fresh_for: Option<Duration>) -> Self {
        Self {
            found: HashMap::new(),
            order: VecDeque::new(),
            most,
            fresh_for,
        }
    }

    pub fn recall(&self, name: &str) -> Option<T> {
        let (found, since) = self.found.get(name)?;
        let is_fresh = self
            .fresh_for
            .is_none_or(|fresh_for| since.elapsed() < fresh_for);
        is_fresh.then(|| found.clone())
    }

    pub fn keep(&mut self, name: String, found: T) {
        if self
            .found
            .insert(name.clone(), (found, Instant::now()))
            .is_none()
        {
            self.order.push_back(name);
        }
        if self.order.len() > self.most
            && let Some(oldest) = self.order.pop_front()
        {
            self.found.remove(&oldest);
        }
    }
}
