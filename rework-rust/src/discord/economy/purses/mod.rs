//! `/coins`, `/daily`, `/work`, `/richest` and what else reads or fills a purse, with the
//! commands on the items. Each command is a type: [`answers::Answered`] runs them all.
pub mod answers;
pub mod choices;
pub mod earnings;
pub mod gifts;
pub mod guide;
pub mod items;
pub mod staff;
pub mod typed;
pub mod wealth;
