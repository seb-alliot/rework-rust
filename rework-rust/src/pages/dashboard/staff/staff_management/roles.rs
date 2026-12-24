//! The grades of the staff and its poles: the ladder each pole climbs, the grades
//! of each pole with who holds them, the roles Discord gives the staff, and the
//! panels that list it on Discord.
use runique::prelude::*;

use super::{
    Staff, Tab, address,
    organisation::{Grade, Organisation, Pole, PoleLook},
    person::DEEDS,
};
use crate::pages::dashboard::shared::{
    form_choices::Choice,
    menu_items::MenuItem,
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{text, text_with},
};

/// The holders drawn beside a grade; the others are counted.
const MOST_DRAWN: usize = 4;

/// As `components/staff/roles.html` takes it.
#[derive(Serialize)]
pub struct Roles {
    summary: String,
    edits: bool,
    /// Only when one of them has two grades or more.
    ladders: Vec<Ladder>,
    poles: Vec<PoleCard>,
    unlinked: Vec<GradeRow>,
    is_empty: bool,
    /// Every grade in the order of promotion, for `roles_tab.js`.
    order: String,
    new_grade: String,
    new_pole: String,
    levels: String,
    settings: Settings,
}

#[derive(Serialize)]
struct Ladder {
    name: String,
    steps: Vec<Step>,
}

#[derive(Serialize)]
struct Step {
    name: String,
    color: String,
    count: usize,
}

#[derive(Serialize)]
struct PoleCard {
    id: String,
    name: String,
    look: PoleLook,
    is_off_staff: bool,
    description: String,
    pole_role: Option<String>,
    leader: Option<ShownMember>,
    led_by: Option<String>,
    parent: Option<String>,
    grades: Vec<GradeRow>,
    menu: Vec<MenuItem>,
    menu_label: String,
    new_grade: String,
}

#[derive(Serialize)]
struct GradeRow {
    id: String,
    name: String,
    color: String,
    is_chief: bool,
    detail: String,
    holders: Vec<ShownMember>,
    more: Option<String>,
    holder_names: String,
    menu: Vec<MenuItem>,
    menu_label: String,
    move_label: String,
}

/// The Discord roles of the staff and the channels of its announcements.
#[derive(Serialize)]
struct Settings {
    roles: Vec<Choice>,
    texts: Vec<Choice>,
    meetings: Vec<Choice>,
    voices: Vec<Choice>,
    base: String,
    test: String,
    former: String,
    announces: String,
    meeting_announces: String,
    meeting_voice: String,
}

/// What a page of the tab is made from.
pub struct Known<'a> {
    pub staff: &'a Staff,
    pub organisation: &'a Organisation,
    pub files: &'a MemberFiles<'a>,
    pub guild_id: &'a str,
    pub here: String,
    /// The server's roles, without their `@`.
    pub roles: Vec<Choice>,
    pub texts: Vec<Choice>,
    pub voices: Vec<Choice>,
    /// The staff's own server, with its channels.
    pub staff_server: Option<StaffServer>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffServer {
    staff_guild_id: Option<String>,
    staff_guild_name: Option<String>,
    #[serde(default)]
    channels: Vec<Choice>,
    #[serde(default)]
    voice_channels: Vec<Choice>,
}

impl Known<'_> {
    /// The tab with `opened` over it.
    pub fn address(&self, opened: &[(&str, &str)]) -> String {
        address(self.guild_id, Tab::Grades, opened)
    }

    pub fn role_name(&self, id: &str) -> String {
        let role = self.roles.iter().find(|role| role.id == id);
        role.map_or_else(|| id.to_string(), |role| role.name.clone())
    }

    fn holders(&self, grade: &str) -> Vec<&super::answer::Member> {
        let active = self.staff.active();
        active.filter(|member| member.grade == grade).collect()
    }
}

impl Roles {
    pub fn of(known: &Known) -> Self {
        let organisation = known.organisation;
        let edits = known.staff.rights.writes_grades;
        let ladders: Vec<_> = organisation
            .poles
            .iter()
            .map(|pole| (pole.name.clone(), Some(pole.id.as_str())))
            .chain([(text("sx_ladder_unattached"), None)])
            .map(|(name, pole)| Ladder {
                name,
                steps: organisation
                    .grades_of(pole)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .map(|grade| Step {
                        name: grade.name.clone(),
                        color: organisation.color_of(&grade.name),
                        count: known.holders(&grade.name).len(),
                    })
                    .collect(),
            })
            .filter(|ladder| !ladder.steps.is_empty())
            .collect();
        Self {
            summary: text_with(
                "sx_roles_summary",
                &[
                    ("h", &organisation.poles.len().to_string()),
                    ("r", &organisation.grades.len().to_string()),
                ],
            ),
            edits,
            ladders: if ladders.iter().any(|ladder| ladder.steps.len() > 1) {
                ladders
            } else {
                Vec::new()
            },
            poles: organisation
                .poles
                .iter()
                .map(|pole| PoleCard::of(known, pole))
                .collect(),
            unlinked: organisation
                .grades_of(None)
                .map(|grade| GradeRow::of(known, grade))
                .collect(),
            is_empty: organisation.poles.is_empty() && organisation.grades.is_empty(),
            order: organisation.order(),
            new_grade: known.address(&[("role", "new")]),
            new_pole: known.address(&[("pole", "new")]),
            levels: known.address(&[("levels", "all")]),
            settings: Settings::of(known),
        }
    }
}

impl PoleCard {
    fn of(known: &Known, pole: &Pole) -> Self {
        let organisation = known.organisation;
        let new_grade = known.address(&[("role", "new"), ("in", &pole.id)]);
        let grades: Vec<_> = organisation.grades_of(Some(&pole.id)).collect();
        let leader = pole.responsable_user_id.as_deref().and_then(|id| {
            let member = known.staff.member(id)?;
            let name = member.name();
            Some(
                known
                    .files
                    .show(id, Some(&name), member.avatar_url.as_deref()),
            )
        });
        let children = organisation
            .poles
            .iter()
            .filter(|each| each.parent_hierarchy_id.as_ref() == Some(&pole.id))
            .count();
        let impacts: Vec<_> = [
            ("sm_impact_hierarchy_roles", grades.len()),
            ("sm_impact_hierarchy_members", pole.member_grades.len()),
            ("sm_impact_hierarchy_children", children),
        ]
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(name, count)| text_with(name, &[("n", &count.to_string())]))
        .collect();
        let menu = vec![
            MenuItem {
                label: text("sx_add_grade_here"),
                icon: "plus",
                href: new_grade.clone(),
                ..Default::default()
            },
            MenuItem {
                label: text("sm_title_import_members"),
                description: text("sx_import_desc"),
                icon: "download",
                href: known.address(&[("import", &pole.id)]),
                ..Default::default()
            },
            MenuItem {
                label: text("sm_title_edit_hierarchy"),
                icon: "pencil",
                href: known.address(&[("pole", &pole.id)]),
                ..Default::default()
            },
            MenuItem {
                label: text("sm_title_delete_hierarchy"),
                icon: "trash-2",
                sends: format!("{}/poles/{}/delete", known.here, pole.id),
                form: DEEDS,
                tone: "danger",
                confirms: asked(
                    &text("sm_confirm_delete_hierarchy_title"),
                    &text("sm_confirm_delete_hierarchy_desc"),
                    &impacts,
                ),
                ..Default::default()
            },
        ];
        Self {
            id: pole.id.clone(),
            name: pole.name.clone(),
            look: pole.look(),
            is_off_staff: pole.is_off_staff(),
            description: pole.description.clone().unwrap_or_default(),
            pole_role: pole
                .pole_role_id
                .as_deref()
                .map(|id| text_with("sx_pole_role_badge", &[("name", &known.role_name(id))])),
            led_by: leader
                .as_ref()
                .map(|leader| text_with("sx_led_by", &[("name", &leader.name)])),
            leader,
            parent: pole
                .parent_hierarchy_id
                .as_deref()
                .and_then(|id| organisation.pole(id))
                .map(|parent| text_with("sx_reports_to", &[("name", &parent.name)])),
            grades: grades
                .into_iter()
                .map(|grade| GradeRow::of(known, grade))
                .collect(),
            menu_label: text_with("sx_hierarchy_menu", &[("name", &pole.name)]),
            menu,
            new_grade,
        }
    }
}

impl GradeRow {
    fn of(known: &Known, grade: &Grade) -> Self {
        let holders = known.holders(&grade.name);
        let linked = grade.discord_role_id.as_deref().map_or_else(
            || text("sm_role_custom"),
            |id| format!("@{}", known.role_name(id)),
        );
        let weight = text_with(
            "sm_role_weight_label",
            &[("level", &grade.level.unwrap_or_default().to_string())],
        );
        let mut impacts = Vec::new();
        // Blacklisted ones too, whatever the case of the grade.
        let wearers = known.staff.members.iter();
        let wearers = wearers
            .filter(|member| member.grade.to_lowercase() == grade.name.to_lowercase())
            .count();
        if wearers > 0 {
            impacts.push(text_with(
                "sm_impact_role_members",
                &[("n", &wearers.to_string())],
            ));
        }
        if let Some(pole) = grade
            .hierarchy_id
            .as_deref()
            .and_then(|id| known.organisation.pole(id))
        {
            impacts.push(text_with(
                "sm_impact_role_hierarchy",
                &[("name", &pole.name)],
            ));
        }
        let menu = vec![
            MenuItem {
                label: text("sm_title_edit_role"),
                icon: "pencil",
                href: known.address(&[("role", &grade.id)]),
                ..Default::default()
            },
            MenuItem {
                label: text("sm_title_delete_role"),
                icon: "trash-2",
                sends: format!("{}/grades/{}/delete", known.here, grade.id),
                form: DEEDS,
                tone: "danger",
                confirms: asked(
                    &text_with("sm_confirm_delete_role_title", &[("name", &grade.name)]),
                    &text("sm_confirm_delete_role_desc"),
                    &impacts,
                ),
                ..Default::default()
            },
        ];
        Self {
            id: grade.id.clone(),
            name: grade.name.clone(),
            color: grade.color.clone().unwrap_or_default(),
            is_chief: grade.is_responsable,
            detail: format!("{linked} · {weight}"),
            holder_names: holders
                .iter()
                .map(|member| member.name())
                .collect::<Vec<_>>()
                .join(", "),
            more: (holders.len() > MOST_DRAWN).then(|| format!("+{}", holders.len() - MOST_DRAWN)),
            holders: holders
                .iter()
                .take(MOST_DRAWN)
                .map(|member| {
                    let name = member.name();
                    known
                        .files
                        .show(&member.user_id, Some(&name), member.avatar_url.as_deref())
                })
                .collect(),
            menu,
            menu_label: text_with("sx_role_menu", &[("name", &grade.name)]),
            move_label: text_with("sx_move_role_hint", &[("name", &grade.name)]),
        }
    }
}

impl Settings {
    fn of(known: &Known) -> Self {
        let config = &known.staff.config;
        let server = known
            .staff_server
            .as_ref()
            .filter(|server| server.staff_guild_id.is_some());
        let staff_name = server
            .and_then(|server| {
                server
                    .staff_guild_name
                    .clone()
                    .or_else(|| server.staff_guild_id.clone())
            })
            .unwrap_or_default();
        let theirs = |channels: &[Choice], mark: &str| -> Vec<Choice> {
            channels
                .iter()
                .map(|channel| Choice {
                    id: channel.id.clone(),
                    name: format!("{mark}{} - Staff ({staff_name})", channel.name),
                })
                .collect()
        };
        let texts = known.texts.clone();
        let meetings = texts
            .iter()
            .cloned()
            .chain(server.map_or_else(Vec::new, |server| theirs(&server.channels, "#")))
            .collect();
        let voices = known
            .voices
            .iter()
            .map(|voice| Choice {
                id: voice.id.clone(),
                name: voice.name.trim_start_matches("🔊 ").to_string(),
            })
            .chain(server.map_or_else(Vec::new, |server| theirs(&server.voice_channels, "")))
            .collect();
        let kept = |value: &Option<String>| value.clone().unwrap_or_default();
        Self {
            roles: known.roles.clone(),
            texts,
            meetings,
            voices,
            base: kept(&config.base_staff_role_id),
            test: kept(&config.test_staff_role_id),
            former: kept(&config.former_staff_role_id),
            announces: kept(&config.staff_announcement_channel_id),
            meeting_announces: kept(&config.meeting_announcement_channel_id),
            meeting_voice: kept(&config.meeting_voice_channel_id),
        }
    }
}

/// A question, what it explains, and what goes with the answer.
fn asked(question: &str, detail: &str, impacts: &[String]) -> String {
    let mut said = vec![question.to_string(), detail.to_string()];
    said.extend(impacts.iter().map(|impact| format!("• {impact}")));
    said.retain(|line| !line.is_empty());
    said.join("\n\n")
}
