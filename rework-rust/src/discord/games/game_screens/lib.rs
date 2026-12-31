//! What the screens of the game have in common, whichever crate draws them.
//!
//! A [`Seat`] is who plays and what they pressed; a [`Screen`] draws a [`View`] for it
//! and shows it; a [`Panel`] names the buttons of a family of screens and says who may
//! press them.
pub mod earnings;
pub mod icons;
pub mod lists;
pub mod panels;
pub mod pieces;
pub mod potions;
pub mod screens;
mod seat;
pub mod texts;
mod view;

pub use self::{
    earnings::EarningTexts,
    icons::{GameIcons, Gauge},
    lists::FittedList,
    panels::{Panel, Route, Rpg, Tower},
    pieces::Piece,
    potions::QuickDrinks,
    screens::Screen,
    seat::Seat,
    texts::GameText,
    view::View,
};
