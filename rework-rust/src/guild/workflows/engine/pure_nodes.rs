//! The nodes that only compute: fixed values, comparisons, texts and figures.
use runique::prelude::serde_json::Value;

use super::{input, outputs, texts};
use crate::{
    effects::{Inputs, Outputs},
    graph::Node,
    values::{ChannelValue, MemberValue, RoleValue, as_bool, as_list, as_number, as_text, number},
};
use base_writing::sent_values::{is_truthy, length};

/// What `node` gives, nothing for a kind that gives nothing.
pub(super) fn compute(node: &Node, inputs: &Inputs) -> Outputs {
    let value = |value: Value| outputs([("value", value)]);
    let text = |port: &str| as_text(input(inputs, port));
    let figure = |port: &str| as_number(input(inputs, port));
    let is_on = |port: &str| as_bool(input(inputs, port));
    let operator = node.setting("operator").as_str().unwrap_or_default();
    let minds_case = || is_truthy(node.setting("caseSensitive"));

    let result: Value = match node.kind.as_str() {
        "ConstText" => return value(as_text(node.setting("value")).into()),
        "ConstNumber" => return value(number(as_number(node.setting("value")))),
        "ConstBoolean" => return value(is_truthy(node.setting("value")).into()),
        "FormatText" => {
            let template = as_text(node.setting("template"));
            return value(texts::filled(&template, inputs).into());
        }
        "HasRole" => has_role(inputs).into(),
        "HasAnyRole" => has_any_role(inputs).into(),
        "ChannelEquals" => is_same_channel(inputs).into(),
        "TextStartsWith" => texts::starts_with(&text("text"), &text("search")).into(),
        "TextContains" => texts::contains(&text("text"), &text("search"), minds_case()).into(),
        "TextEquals" => texts::equals(&text("a"), &text("b"), minds_case()).into(),
        "TextLength" => length(&text("text")).into(),
        "Concat" => {
            let separator = node.setting("separator").as_str().unwrap_or_default();
            format!("{}{separator}{}", text("a"), text("b")).into()
        }
        "Compare" => compare(figure("a"), figure("b"), operator).into(),
        "Math" => number(calculate(figure("a"), figure("b"), operator)),
        "Logic" if operator == "or" => (is_on("a") || is_on("b")).into(),
        "Logic" => (is_on("a") && is_on("b")).into(),
        "Not" => (!is_on("value")).into(),
        "ListLength" => as_list(input(inputs, "list")).len().into(),
        _ => return Outputs::new(),
    };
    outputs([("result", result)])
}

fn has_role(inputs: &Inputs) -> bool {
    let member = MemberValue::read(input(inputs, "member"));
    let role = RoleValue::read(input(inputs, "role"));
    member
        .zip(role)
        .is_some_and(|(member, role)| member.role_ids.contains(&role.id))
}

/// The roles come as their identifiers, with commas between them.
fn has_any_role(inputs: &Inputs) -> bool {
    let Some(member) = MemberValue::read(input(inputs, "member")) else {
        return false;
    };
    let wanted = as_text(input(inputs, "roles"));
    let mut wanted = wanted.split(',').map(str::trim);
    wanted.any(|wanted| member.role_ids.iter().any(|role_id| role_id == wanted))
}

fn is_same_channel(inputs: &Inputs) -> bool {
    let one = ChannelValue::read(input(inputs, "a"));
    let other = ChannelValue::read(input(inputs, "b"));
    one.zip(other)
        .is_some_and(|(one, other)| one.id == other.id)
}

fn compare(a: f64, b: f64, operator: &str) -> bool {
    match operator {
        "gte" => a >= b,
        "lt" => a < b,
        "lte" => a <= b,
        "eq" => a == b,
        "neq" => a != b,
        _ => a > b,
    }
}

/// Divided by zero, zero: an infinite number can't be kept nor used.
fn calculate(a: f64, b: f64, operator: &str) -> f64 {
    match operator {
        "sub" => a - b,
        "mul" => a * b,
        "div" if b == 0.0 => 0.0,
        "div" => a / b,
        _ => a + b,
    }
}
