//! What the staff lets pile up.
use super::{
    reading::Read,
    report::{Category, Link, Report, Severity},
};

const HYGIENE: Category = Category::Hygiene;

pub fn check(read: &Read, report: &mut Report) {
    let id = "hygiene.sanctions_without_reason";
    match read.waiting.sanctions {
        None => report.skip("skip_reasonless"),
        Some((total, without)) if total > 20 && without as f64 / total as f64 > 0.25 => {
            let percent = (without as f64 / total as f64 * 100.0).round();
            report.flag(
                (HYGIENE, id),
                Severity::Info,
                3,
                "reasonless",
                &[("percent", &percent.to_string())],
            );
        }
        Some((0, _)) => {}
        Some(_) => {
            let detail = report.say("reasonless_ok_detail");
            report.approve(HYGIENE, id, report.say("reasonless_ok_title"), detail);
        }
    }

    // What the staff decides teaches the detection.
    if let Some(waiting) = read.waiting.double_accounts
        && waiting > 25
    {
        let link = Link {
            href: "/security/accounts/detections",
            label: report.say("dc_link"),
        };
        report
            .flag(
                (HYGIENE, "hygiene.pending_dc_samples"),
                Severity::Info,
                3,
                "dc",
                &[("count", &waiting.to_string())],
            )
            .link = Some(link);
    }

    if let Some(waiting) = read.waiting.reports
        && waiting > 10
    {
        report.flag(
            (HYGIENE, "hygiene.pending_reports"),
            Severity::Warning,
            4,
            "pending_reports",
            &[("count", &waiting.to_string())],
        );
    }

    let roles = read.server.roles.len();
    if roles > 150 {
        report.flag(
            (HYGIENE, "hygiene.role_count"),
            Severity::Info,
            2,
            "role_count",
            &[("count", &roles.to_string())],
        );
    }
}
