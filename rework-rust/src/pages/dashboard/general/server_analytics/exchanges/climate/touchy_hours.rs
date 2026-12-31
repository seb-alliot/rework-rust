//! The day × hour grid, brought from UTC to the server's time.
use runique::{
    chrono::{Offset, Utc},
    chrono_tz::Tz,
};

use super::{
    DAYS,
    bot_answers::Slot,
    page_parts::{HeatCell, HeatRow},
    written_rate,
};
use server_analytics_frame::drawing::chart_card::written_number;
use tools::writing::translated_texts::{labeled, text};

pub(super) fn hour_labels() -> Vec<String> {
    (0..24)
        .map(|hour| {
            if hour % 3 == 0 {
                format!("{hour}h")
            } else {
                String::new()
            }
        })
        .collect()
}

pub(super) fn heat_rows(heatmap: &[Vec<Slot>], zone: &Tz) -> Vec<HeatRow> {
    let offset = (f64::from(
        Utc::now()
            .with_timezone(zone)
            .offset()
            .fix()
            .local_minus_utc(),
    ) / 3600.0)
        .round() as i64;
    let mut grid = [[Slot::default(); 24]; 7];
    for (day, row) in heatmap.iter().enumerate().take(7) {
        for (hour, slot) in row.iter().enumerate().take(24) {
            let moved = ((day * 24 + hour) as i64 + offset).rem_euclid(168) as usize;
            let target = &mut grid[moved / 24][moved % 24];
            target.analyzed += slot.analyzed;
            target.toxic += slot.toxic;
        }
    }
    let rate_of = |slot: &Slot| {
        if slot.analyzed > 0.0 {
            slot.toxic / slot.analyzed
        } else {
            0.0
        }
    };
    let highest = grid.iter().flatten().map(rate_of).fold(0.0001, f64::max);
    grid.iter()
        .zip(DAYS)
        .map(|(row, day)| {
            let day = text(day);
            HeatRow {
                cells: row
                    .iter()
                    .enumerate()
                    .map(|(hour, slot)| {
                        let strength = (slot.analyzed > 0.0 && slot.toxic > 0.0).then(|| {
                            (12.0 + (rate_of(slot) / highest).min(1.0) * 78.0).round() as i64
                        });
                        HeatCell {
                            strength,
                            is_strong: strength.is_some_and(|strength| strength > 55),
                            title: labeled(
                                format!("{day} {hour} h"),
                                format!(
                                    "{} ({} / {})",
                                    if slot.analyzed > 0.0 {
                                        written_rate(rate_of(slot) * 100.0)
                                    } else {
                                        "—".to_string()
                                    },
                                    written_number(slot.toxic),
                                    written_number(slot.analyzed)
                                ),
                            ),
                        }
                    })
                    .collect(),
                day,
            }
        })
        .collect()
}
