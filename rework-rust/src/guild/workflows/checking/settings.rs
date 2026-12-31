//! What is set in the nodes, and never goes through a wire: left empty or wrong, the
//! automation would never start, or start all the time, without a word.
// Bot: packages/shared/src/workflow/validate.ts, `validateGraph`.
use super::Issue;
use crate::{
    graph::{
        Graph, Node,
        catalog::{self, CooldownScope, DaysSince, MOST_MEMBER_DAYS, variable_name},
        filters::{channels_of, member_days_of},
    },
    values::written_number,
};
use base_scheduling::cron;

const THRESHOLD: &str = "threshold";
/// The largest whole number JavaScript counts to without a mistake.
const LARGEST_WHOLE: f64 = 9_007_199_254_740_991.0;

pub fn check<'a>(graph: &'a Graph, issues: &mut Vec<Issue<'a>>) {
    let nodes = &graph.nodes;
    issues.extend(nodes.iter().filter_map(wrong_schedule));
    issues.extend(nodes.iter().filter_map(wrong_days));
    issues.extend(nodes.iter().filter_map(wrong_threshold));
    let trigger = graph.trigger();
    issues.extend(nodes.iter().filter_map(|node| wide_cooldown(node, trigger)));
    if deletes_everything(graph) {
        let deletions = nodes.iter().filter(|node| node.kind == "DeleteMessage");
        issues.extend(deletions.map(|node| {
            let message = "Aucun salon n'est choisi sur le déclencheur : chaque message posté sur le serveur sera supprimé.";
            Issue::warning("SERVER_WIDE_DELETE", message).on(&node.id)
        }));
    }
    issues.extend(nodes.iter().filter_map(unnamed_variable));
}

fn wrong_schedule(node: &Node) -> Option<Issue<'_>> {
    if node.kind != "OnSchedule" {
        return None;
    }
    let expression = node.setting("cron").as_str().unwrap_or_default();
    let issue = if expression.trim().is_empty() {
        let message = "La planification n'est pas renseignée.";
        Issue::error("MISSING_SCHEDULE", message)
    } else if !cron::is_valid(expression) {
        let message = format!("Planification illisible : « {expression} ».");
        Issue::error("INVALID_SCHEDULE", message)
    } else {
        return None;
    };
    Some(issue.on(&node.id))
}

fn wrong_days(node: &Node) -> Option<Issue<'_>> {
    DaysSince::of_trigger(&node.kind)?;
    // Each trigger on its own, should there be several.
    let alone = Graph {
        nodes: vec![node.clone()],
        edges: Vec::new(),
    };
    if member_days_of(&alone).is_some() {
        return None;
    }
    let message = format!("Le nombre de jours doit être un entier entre 1 et {MOST_MEMBER_DAYS}.");
    Some(Issue::error("INVALID_MEMBER_DAYS", message).on(&node.id))
}

/// One never set is worth its usual value.
fn wrong_threshold(node: &Node) -> Option<Issue<'_>> {
    let offered = catalog::node(&node.kind)?.setting(THRESHOLD)?;
    let set = node.config.get(THRESHOLD)?;
    let least = offered.min.unwrap_or(1.0);
    let most = offered.max.unwrap_or(LARGEST_WHOLE);
    let is_right = set
        .as_f64()
        .is_some_and(|set| set.fract() == 0.0 && (least..=most).contains(&set));
    if is_right {
        return None;
    }
    let (least, most) = (written_number(least), written_number(most));
    let message = format!("Le palier doit être un entier entre {least} et {most}.");
    Some(Issue::error("INVALID_THRESHOLD", message).on(&node.id))
}

/// A cooldown by member after a trigger without one would hold the whole server back.
fn wide_cooldown<'a>(node: &'a Node, trigger: Option<&Node>) -> Option<Issue<'a>> {
    if node.kind != "Cooldown" {
        return None;
    }
    let scope = CooldownScope::of(node.setting("scope")).output()?;
    let trigger = trigger.and_then(|trigger| catalog::node(&trigger.kind));
    if trigger.is_some_and(|known| known.outputs.iter().any(|port| port.id == scope)) {
        return None;
    }
    let mut choices = catalog::node(&node.kind)?.setting("scope")?.options.iter();
    let held = choices.find(|choice| choice.value == scope);
    let held = held.map_or(scope, |choice| choice.label.as_str());
    let absent = if scope == "member" { "membre" } else { "salon" };
    let message = format!(
        "Le déclencheur ne précise aucun {absent} : le délai prévu pour {held} vaudra pour tout le serveur."
    );
    Some(Issue::warning("COOLDOWN_SCOPE", message).on(&node.id))
}

/// « Message envoyé » without a channel nor a condition: all that is posted would go.
fn deletes_everything(graph: &Graph) -> bool {
    let is_any_message = graph
        .trigger()
        .is_some_and(|trigger| trigger.kind == "OnMessageSend");
    let mut nodes = graph.nodes.iter();
    is_any_message
        && channels_of(graph).is_empty()
        && !nodes.any(|node| matches!(node.kind.as_str(), "If" | "Switch"))
}

fn unnamed_variable(node: &Node) -> Option<Issue<'_>> {
    let uses_one = matches!(
        node.kind.as_str(),
        "GetVariable" | "AddToVariable" | "SetVariable"
    );
    if !uses_one || !variable_name(node.setting("name")).is_empty() {
        return None;
    }
    let label = catalog::node(&node.kind).map_or(node.kind.as_str(), |known| known.label.as_str());
    let message = format!("{label} : le nom de la variable n'est pas renseigné.");
    Some(Issue::error("VARIABLE_NAME", message).on(&node.id))
}
