//! What a member earns by themselves, told alike by `/daily` and `/work` and by the buttons
//! of the game.
use crate::seat::Seat;
use guild_progression::players::Playing;

/// The stories of a day of work, `b5_work_msg_1` and the next ones.
pub const STORIES: i32 = 10;

/// A day of work once paid.
pub struct Shift {
    /// Its story, from 1 to [`STORIES`].
    pub story: i32,
    pub salary: i32,
    pub xp: i32,
    pub balance: i32,
    pub level_up: Option<i32>,
}

pub trait EarningTexts {
    /// What the member has now.
    fn purse(&self, balance: i32) -> String;

    /// How long they kept claiming, under the coins of the day.
    fn streak_line(&self, streak: i32) -> String;

    /// What a day of work brought, and the fields under it.
    fn told_shift(&self, shift: &Shift) -> (String, Vec<(String, String, bool)>);
}

impl EarningTexts for Seat<'_> {
    fn purse(&self, balance: i32) -> String {
        format!("**{balance}** {}", self.settings().currency_emoji)
    }

    fn streak_line(&self, streak: i32) -> String {
        if streak <= 1 {
            self.said("rpg_daily_streak_start")
        } else {
            self.said_with("rpg_daily_streak_value", &[("streak", &streak.to_string())])
        }
    }

    fn told_shift(&self, shift: &Shift) -> (String, Vec<(String, String, bool)>) {
        let settings = self.settings();
        let gained: [(&str, &str); 5] = [
            ("story", &self.said(&format!("b5_work_msg_{}", shift.story))),
            ("salary", &shift.salary.to_string()),
            ("emoji", &settings.currency_emoji),
            ("name", &settings.currency_name),
            ("xp", &shift.xp.to_string()),
        ];
        let mut fields = vec![(
            self.said("b5_work_new_balance"),
            self.purse(shift.balance),
            false,
        )];
        if let Some(level) = shift.level_up {
            let level = level.to_string();
            fields.push((
                self.said("b5_work_levelup_title"),
                self.said_with("b5_work_levelup_desc", &[("level", &level)]),
                false,
            ));
        }
        (self.said_with("b5_work_done_desc", &gained), fields)
    }
}
