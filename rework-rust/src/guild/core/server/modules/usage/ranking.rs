//! The modules a server uses the most.
use std::cmp::Reverse;

use runique::prelude::*;

use super::{Speed, Usage};

/// The modules a summary ranks.
const RANKED: usize = 10;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rank {
    pub module_name: String,
    pub total_usage: i64,
    pub avg_execution_time_ms: f64,
    pub error_rate: f64,
}

/// What a module counted over the days read.
#[derive(Default)]
struct Totals {
    usage: i64,
    executions: i64,
    errors: i64,
    time: f64,
}

/// The modules used the most, with their mean time and share of errors.
pub fn ranking(usage: &[Usage], performance: &[Speed]) -> Vec<Rank> {
    // In the order they are met: it settles the ties.
    let mut order: Vec<&str> = Vec::new();
    let mut totals: HashMap<&str, Totals> = HashMap::new();
    let names = usage.iter().map(|line| line.module_name.as_str());
    for name in names.chain(performance.iter().map(|line| line.module_name.as_str())) {
        totals.entry(name).or_insert_with(|| {
            order.push(name);
            Totals::default()
        });
    }
    for line in usage {
        if let Some(total) = totals.get_mut(line.module_name.as_str()) {
            total.usage += i64::from(line.total_usage);
        }
    }
    for line in performance {
        if let Some(total) = totals.get_mut(line.module_name.as_str()) {
            total.executions += i64::from(line.total_executions);
            total.errors += i64::from(line.error_count);
            total.time += line.avg_execution_time_ms * f64::from(line.total_executions);
        }
    }
    let mut ranks: Vec<Rank> = order
        .into_iter()
        .filter_map(|name| {
            let total = totals.get(name)?;
            let mean = |sum: f64| {
                if total.executions > 0 {
                    sum / total.executions as f64
                } else {
                    0.0
                }
            };
            Some(Rank {
                module_name: name.to_string(),
                total_usage: total.usage,
                avg_execution_time_ms: mean(total.time),
                error_rate: mean(total.errors as f64) * 100.0,
            })
        })
        .collect();
    ranks.sort_by_key(|rank| Reverse(rank.total_usage));
    ranks.truncate(RANKED);
    ranks
}
