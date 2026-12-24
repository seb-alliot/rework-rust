//! The page a form was sent from: its tab and its filters, which the answer keeps.
use runique::{
    axum::http::Uri, http::request::Request as Page, prelude::*, serde::de::DeserializeOwned,
};

use super::{member_visit::Visit, page_links::link_to};
use crate::dashboard::shared::answers::route_answers::query_in;

pub struct OpenedPage {
    /// What follows the page in the address; empty for its first tab.
    pub tab: String,
    /// What the address asks, without its `?`.
    query: String,
    here: String,
}

impl OpenedPage {
    /// `path`: the page, as `/reputation`. Sent from elsewhere, it is its first tab.
    pub fn of(visit: &Visit, request: &Page, path: &str) -> Self {
        let here = link_to(visit.guild_id(), path);
        // htmx says the address the browser shows, the browser the one of the page.
        let opened = ["hx-current-url", "referer"].iter().find_map(|name| {
            let address = request.headers.get(*name)?.to_str().ok()?;
            address.parse::<Uri>().ok()
        });
        let opened = opened.as_ref().and_then(|address| {
            let tab = address.path().strip_prefix(&here)?;
            (tab.is_empty() || tab.starts_with('/'))
                .then(|| (tab.trim_matches('/'), address.query().unwrap_or_default()))
        });
        let (tab, query) = opened.unwrap_or_default();
        Self {
            tab: tab.to_string(),
            query: query.to_string(),
            here,
        }
    }

    pub fn address(&self) -> String {
        let mut address = self.here.clone();
        if !self.tab.is_empty() {
            address.push_str(&format!("/{}", self.tab));
        }
        if !self.query.is_empty() {
            address.push_str(&format!("?{}", self.query));
        }
        address
    }

    /// The same page, whose address asks `query` instead.
    pub fn asking(mut self, query: &str) -> Self {
        self.query = query.to_string();
        self
    }

    /// The filters, as the page reads them.
    pub fn asked<T: DeserializeOwned + Default>(&self) -> T {
        query_in(&format!("/?{}", self.query))
            .map(|Query(asked)| asked)
            .unwrap_or_default()
    }

    /// For a form sent without htmx: the page is opened again, and says `said`.
    pub async fn again(&self, request: &Page, said: &str) -> Response {
        if !said.is_empty() {
            success!(request.notices => said);
        }
        Redirect::to(&self.address()).into_response()
    }
}
