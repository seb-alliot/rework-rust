//! What this page answers, as sent in JSON.

use runique::prelude::Serialize;

#[derive(Serialize)]
pub struct ReportAnswer {
    pub report: ShownVisits,
}

#[derive(Serialize)]
pub struct ShownVisits {
    pub from: String,
    pub to: String,
    pub funnel: VisitFunnel,
    pub totals: VisitTotals,
    pub previous: PreviousVisits,
    pub daily: Vec<VisitsOfDay>,
    pub pages: Vec<VisitsOfPage>,
    pub referrers: Vec<ListedReferrer>,
    pub devices: Vec<ListedDevice>,
}

#[derive(Serialize)]
pub struct PreviousVisits {
    pub views: i64,
    pub visitors: u64,
}

#[derive(Serialize)]
pub struct VisitTotals {
    pub views: i64,
    pub visitors: i64,
}

#[derive(Serialize)]
pub struct VisitFunnel {
    pub visitors: i64,
    pub clickers: u64,
    pub clicks: i64,
    pub arrivals: usize,
    pub eligible: usize,
    pub retained: usize,
    pub attributable: bool,
    pub sources: Vec<ListedSource>,
}

#[derive(Serialize)]
pub struct ListedDevice {
    pub device: String,
    pub views: i64,
}

#[derive(Serialize)]
pub struct ListedReferrer {
    pub host: String,
    pub views: i64,
}

#[derive(Serialize)]
pub struct VisitsOfPage {
    pub path: String,
    pub views: i64,
    pub visitors: i64,
}

#[derive(Serialize)]
pub struct ListedSource {
    pub source: String,
    pub clicks: i64,
}

#[derive(Serialize)]
pub struct VisitsOfDay {
    pub date: String,
    pub views: i64,
    pub visitors: i64,
}
