//! The dossier of one sanction, opened by `?sanction=`: who and what in its
//! column, its report beside, read or written, as `SanctionDossier.svelte`,
//! `SanctionReportView.svelte` and the form of `Sanctions.svelte`.
mod shown_report;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    evidence,
    labels::{duration_label, status_label, type_label},
    rules::ShownRule,
    saved::{Report, Sanction},
};
use dashboard_frame::{
    people::shown_members::{MemberFiles, ShownMember},
    visit::member_visit::Visit,
};
use shown_report::{ReportForm, ShownReport};
use tools::{
    page::transcript_window::Proposed,
    writing::translated_texts::{date_and_time, text},
};

/// Discord's own picture, for who has none.
const NO_AVATAR: &str = "https://cdn.discordapp.com/embed/avatars/0.png";

/// What a transcript takes on each side of the sanction.
const AROUND_SANCTION: Duration = Duration::from_secs(3 * 60 * 60);

/// Who reads the dossier, and what they may do with it.
pub struct Reader<'a> {
    pub id: &'a str,
    pub may_moderate: bool,
    pub is_admin: bool,
    /// Writes the settings: opens a report without proof to complete it.
    pub may_configure: bool,
    /// Makes transcripts of the logs.
    pub may_transcribe: bool,
}

#[derive(Serialize)]
pub struct Dossier {
    id: String,
    title: String,
    subtitle: String,
    pictures: Vec<Picture>,
    facts: Vec<Fact>,
    /// The address without the dossier.
    closes_to: String,
    /// `view`, `create` or `edit`.
    mode: &'static str,
    report: Option<ShownReport>,
    form: Option<ReportForm>,
    /// The address of the report being written, while it is read.
    edits: Option<String>,
    /// The address of the report read, while it is written.
    cancels: String,
    may_create: bool,
    may_delete: bool,
    /// Where its report is sent, once `sent_to` says from which page.
    sends: Option<String>,
    /// Where the proofs of its report are asked.
    evidence: String,
    /// Where it is deleted from.
    removes: String,
    /// What the delete asks, then the word to write.
    deletes: String,
    delete_word: String,
    /// The window that transcribes what happened around the sanction.
    transcripts: Option<String>,
}

#[derive(Serialize)]
struct Picture {
    src: String,
    alt: String,
    href: Option<String>,
}

#[derive(Serialize)]
struct Fact {
    label: String,
    value: String,
    href: Option<String>,
    image_url: Option<String>,
}

/// The sanction to open, and where from.
pub struct Opening<'a> {
    pub sanction: &'a Sanction,
    pub report: Option<&'a Report>,
    /// The rules a report can name.
    pub offered: &'a [ShownRule],
    pub reader: &'a Reader<'a>,
    pub wants_edit: bool,
    pub closes_to: String,
    /// The address of the dossier itself.
    pub opened: String,
}

impl Dossier {
    pub async fn ask(
        visit: &Visit,
        members: &MemberFiles<'_>,
        opening: Opening<'_>,
        zone: &Tz,
    ) -> Self {
        let Opening {
            sanction,
            report,
            offered,
            reader,
            wants_edit,
            closes_to,
            opened,
        } = opening;
        let author = report.map(|report| report.created_by_user_id.as_str());
        let ids: Vec<&str> = [
            Some(sanction.target_user_id.as_str()),
            Some(sanction.moderator_user_id.as_str()),
            author,
        ]
        .into_iter()
        .flatten()
        .collect();
        let faces = named_members::members(visit, &ids).await;
        let face = |id: &str| {
            faces
                .get(id)
                .and_then(|face| face.avatar_url.clone())
                .unwrap_or_else(|| NO_AVATAR.to_string())
        };
        let target = members.show(&sanction.target_user_id, Some(&sanction.target_tag), None);
        let moderator = members.show(
            &sanction.moderator_user_id,
            Some(&sanction.moderator_tag),
            None,
        );
        let facts = facts_of(sanction, (&target, &moderator), &face, zone);
        let pictures = [&target, &moderator]
            .into_iter()
            .map(|member| Picture {
                src: face(&member.id),
                alt: member.name.clone(),
                href: member.file.clone(),
            })
            .collect();
        let may_create = reader.may_moderate
            && report.is_none()
            && sanction.moderator_user_id == reader.id
            && !offered.is_empty();
        let may_edit = reader.may_moderate
            && report
                .is_some_and(|report| report.created_by_user_id == reader.id || reader.is_admin);
        // A report without proof opens on its form, for who issued the sanction
        // or writes the settings.
        let completes = report.is_some_and(Report::lacks_proof)
            && (sanction.moderator_user_id == reader.id || reader.may_configure);
        let mode = match report {
            None => "create",
            Some(_) if wants_edit && may_edit || completes => "edit",
            Some(_) => "view",
        };
        let form = match (mode, report) {
            ("create", _) => Some(ReportForm::blank(sanction, offered, may_create)),
            ("edit", Some(report)) => Some(ReportForm::filled(report, offered)),
            _ => None,
        };
        let shown = report
            .filter(|_| mode == "view")
            .map(|report| ShownReport::of(report, offered, members, zone));
        let transcripts = reader.may_transcribe.then(|| {
            let target = sanction.target_user_id.as_str();
            Proposed {
                member: (!target.is_empty()).then_some((target, sanction.target_tag.as_str())),
                ..Proposed::around(sanction.created_at, AROUND_SANCTION)
            }
            .address(visit.guild_id())
        });
        let kind = type_label(&sanction.kind, sanction.weight);
        Self {
            id: sanction.id.clone(),
            subtitle: if sanction.target_tag.is_empty() {
                text("sc_sanction_file")
            } else {
                format!("@{}", sanction.target_tag)
            },
            deletes: format!(
                "{} {} {} {}. {}",
                text("sc_delete_confirm_pre"),
                kind,
                text("sc_for_target"),
                sanction.target_tag,
                text("sc_irreversible"),
            ),
            delete_word: text("sc_delete_keyword"),
            title: kind,
            pictures,
            facts,
            edits: (mode == "view" && may_edit).then(|| format!("{opened}&edit=1")),
            cancels: opened,
            closes_to,
            mode,
            report: shown,
            form,
            may_create,
            may_delete: reader.is_admin,
            sends: None,
            evidence: evidence::address(visit.guild_id()),
            removes: String::new(),
            transcripts,
        }
    }

    /// Written from the sanctions page, at `page`: its forms go through htmx.
    pub fn sent_to(self, page: &str) -> Self {
        let sanction = runique::urlencoding::encode(&self.id);
        let sends = self.form.as_ref().map(|form| {
            if form.is_new {
                format!("{page}/list/{sanction}/report")
            } else {
                format!("{page}/reports/{}", runique::urlencoding::encode(&form.id))
            }
        });
        Self {
            removes: format!("{page}/list/{sanction}/remove"),
            sends,
            ..self
        }
    }

    /// Out of the sanctions page, a sanction isn't deleted.
    pub fn without_delete(self) -> Self {
        Self {
            may_delete: false,
            ..self
        }
    }
}

/// Who the sanction is on and from, when, and why.
fn facts_of(
    sanction: &Sanction,
    (target, moderator): (&ShownMember, &ShownMember),
    face: &dyn Fn(&str) -> String,
    zone: &Tz,
) -> Vec<Fact> {
    let mut facts = vec![
        Fact {
            label: text("sc_applied_to"),
            value: target.name.clone(),
            href: target.file.clone(),
            image_url: Some(face(&target.id)),
        },
        Fact {
            label: text("fiche_applied_by"),
            value: moderator.name.clone(),
            href: moderator.file.clone(),
            image_url: Some(face(&moderator.id)),
        },
        Fact {
            label: text("mcm_col_date"),
            value: date_and_time(&sanction.created_at, zone),
            href: None,
            image_url: None,
        },
        Fact {
            label: text("mcm_col_status"),
            value: status_label(&sanction.status),
            href: None,
            image_url: None,
        },
    ];
    if sanction
        .duration_seconds
        .is_some_and(|seconds| seconds != 0)
    {
        facts.push(Fact {
            label: text("mcm_duration"),
            value: duration_label(sanction.duration_seconds),
            href: None,
            image_url: None,
        });
    }
    if !sanction.reason.is_empty() {
        facts.push(Fact {
            label: text("mcm_col_reason"),
            value: sanction.reason.clone(),
            href: None,
            image_url: None,
        });
    }
    facts
}
