//! The window a contest is launched from, or kept in under a name:
//! `/dashboard/{guild_id}/giveaways/templates/…` and
//! `/dashboard/{guild_id}/giveaways/contests/launch`. The rules of a template are in
//! `read`, which `guild::giveaways::templates` calls for the page and for
//! `/api/dashboard/guilds/{guild_id}/giveaways/templates`; the bot launches a contest.
use chrono::NaiveDateTime;
use runique::{
    prelude::{
        serde_json::{self, Map, Value, json},
        *,
    },
    translation::t,
};

use super::announcement_look::{LOOK, as_written, look_written};
use base::common::{
    web::{
        response::Failure,
        sent_values::{clamped, length, text},
    },
    writing::format::is_discord_id,
};
use entities_community_life::giveaway_template::{self, ActiveModel};
use form_shared::{
    leave_labels_to_page, name_field_as,
    sent_columns::{as_typed, make_whole},
    sent_in_camel_case,
    settings_parts::{ON, field_text, id_sent, numbers_sent, toggle},
};

/// The longest a draw may last, in minutes: a year.
const LONGEST_DRAW: i32 = 525_600;
const MOST_REWARDS: i32 = 1_000_000;

const TEXTS: [&str; 5] = ["name", "prize", "description", "channel_id", "rpg_item_id"];
const WINNERS: &str = "winner_count";
const NUMBERS: [&str; 3] = [WINNERS, "rpg_xp", "rpg_coins"];
/// What the bot and the routes call the rewards, and their columns.
const REWARDS: [(&str, &str); 2] = [("rpgXp", "rpg_xp"), ("rpgCoins", "rpg_coins")];
const TOGGLES: [(&str, &str); 3] = [
    ("needValidation", "need_validation"),
    ("createDiscordEvent", "create_discord_event"),
    ("ignoreBonuses", "ignore_bonuses"),
];
/// Whether the rewards count: turned off, they are still sent.
const USES_REWARDS: &str = "useRewards";
/// The conditions as the script writes them, sent as `conditions`. Called otherwise than
/// their column: Runique would refuse those that can't be read.
const CONDITIONS: &str = "conditions_sent";
/// How the window says when the contest ends and where it takes its look.
const CHOICES: [&str; 5] = [
    "durationUnit",
    "durationValue",
    "endMode",
    "endsAt",
    "lookSource",
];
const FIELD_TIME: &str = "%Y-%m-%dT%H:%M";

#[form(
    schema = giveaway_template,
    fields = [
        name, prize, description, winner_count, channel_id, rpg_xp, rpg_coins, rpg_item_id,
        need_validation, create_discord_event, ignore_bonuses
    ]
)]
pub struct GiveawayTemplate;

/// When a contest ends.
pub enum Ending {
    /// So many minutes after it is launched.
    After(i64),
    /// At a time on the clock of the browser; `None` when it can't be read.
    At(Option<NaiveDateTime>),
}

/// The bot answers 400 to whatever keeps a template from being written.
fn refused(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

/// A text of `longest` letters at most; a longer one counts as none.
fn short(sent: Option<&Value>, longest: usize) -> Option<String> {
    let text = text(sent);
    (!text.is_empty() && length(text) <= longest).then(|| text.to_string())
}

impl GiveawayTemplate {
    pub const NAME: &'static str = "contest_window";

    /// The template `sent` describes; `NotSet` for the saved configuration it goes with
    /// when it isn't named: correcting a template doesn't part it from that one. Its
    /// conditions and its look come after: `guild::giveaways` checks them as it does
    /// those already saved.
    pub fn read(sent: &Value) -> Result<ActiveModel, Failure> {
        let of = |name: &str| sent.get(name);
        let is_on = |name: &str| of(name) == Some(&Value::Bool(true));
        let name = short(of("name"), 80);
        let name = name.ok_or_else(|| refused("api.giveaway_template_name_invalid"))?;
        let prize = short(of("prize"), 200);
        let prize = prize.ok_or_else(|| refused("api.giveaway_template_prize_invalid"))?;
        let channel_id = of("channelId").and_then(Value::as_str);
        Ok(ActiveModel {
            name: Set(name),
            prize: Set(prize),
            description: Set(short(of("description"), 2_000)),
            winner_count: Set(clamped(of("winnerCount"), 1..=20, 1)),
            duration_minutes: Set(clamped(of("durationMinutes"), 1..=LONGEST_DRAW, 1_440)),
            channel_id: Set(channel_id
                .filter(|id| is_discord_id(id))
                .map(str::to_string)),
            rpg_xp: Set(clamped(of("rpgXp"), 0..=MOST_REWARDS, 0)),
            rpg_coins: Set(clamped(of("rpgCoins"), 0..=MOST_REWARDS, 0)),
            rpg_item_id: Set(short(of("rpgItemId"), 100)),
            need_validation: Set(is_on("needValidation")),
            ignore_bonuses: Set(is_on("ignoreBonuses")),
            create_discord_event: Set(is_on("createDiscordEvent")),
            preset_id: of("presetId").map_or(NotSet, |sent| Set(short(Some(sent), 100))),
            ..Default::default()
        })
    }

    /// Brings its numbers back to whole ones: `read` keeps them within their limits. After
    /// `request.form`.
    pub fn with_whole_numbers(&mut self) {
        make_whole(self.forms_mut(), &NUMBERS);
    }

    pub fn ending(&self) -> Ending {
        if field_text(&self.form, "endMode") == "date" {
            let at = field_text(&self.form, "endsAt");
            // Browsers may add the seconds.
            let at = at.get(..16).unwrap_or(at);
            return Ending::At(NaiveDateTime::parse_from_str(at, FIELD_TIME).ok());
        }
        let count = field_text(&self.form, "durationValue").parse::<i64>().ok();
        let unit = match field_text(&self.form, "durationUnit") {
            "days" => 1_440,
            "hours" => 60,
            _ => 1,
        };
        Ending::After(
            count
                .filter(|count| *count != 0)
                .unwrap_or(1)
                .saturating_mul(unit),
        )
    }

    /// The name of the template; empty, one is found for it.
    pub fn name(&self) -> &str {
        field_text(&self.form, "name")
    }

    /// `POST /giveaways`. `of_the_bot`: the look the bot has without settings.
    pub fn contest(&self, minutes: i64, of_the_bot: &Value) -> Value {
        let mut contest = self.shared(minutes, of_the_bot);
        // Always there, even empty: the bot would otherwise take an inherited one.
        contest.insert(
            "description".into(),
            json!(as_written(&self.form, "description")),
        );
        contest.insert(
            "channelId".into(),
            json!(field_text(&self.form, "channel_id")),
        );
        Value::Object(contest)
    }

    /// `/giveaways/templates`. No item is `null` there, and an empty text above.
    pub fn template(&self, name: &str, minutes: i64, of_the_bot: &Value) -> Value {
        let mut template = self.shared(minutes, of_the_bot);
        template.insert("name".into(), json!(name));
        for (name, column) in [("description", "description"), ("channelId", "channel_id")] {
            template.insert(name.into(), id_sent(&self.form, column));
        }
        if template["rpgItemId"] == "" {
            template.insert("rpgItemId".into(), Value::Null);
        }
        Value::Object(template)
    }

    fn shared(&self, minutes: i64, of_the_bot: &Value) -> Map<String, Value> {
        let form = &self.form;
        let mut numbers = numbers_sent(form, &NUMBERS);
        let mut sent = Map::new();
        if let Some(winners) = numbers.remove(WINNERS) {
            sent.insert("winnerCount".to_string(), winners);
        }
        let rewarded = field_text(form, USES_REWARDS) == ON;
        for (name, column) in REWARDS {
            let given = numbers.remove(column).filter(|_| rewarded);
            sent.insert(name.to_string(), given.unwrap_or(json!(0)));
        }
        let item = if rewarded {
            field_text(form, "rpg_item_id")
        } else {
            ""
        };
        sent.insert("rpgItemId".to_string(), json!(item));
        sent.insert("prize".to_string(), json!(field_text(form, "prize")));
        sent.insert("durationMinutes".to_string(), json!(minutes));
        let conditions = serde_json::from_str::<Value>(field_text(form, CONDITIONS)).ok();
        sent.insert(
            "conditions".to_string(),
            json!(conditions.unwrap_or(json!([]))),
        );
        for (name, column) in TOGGLES {
            sent.insert(name.to_string(), json!(field_text(form, column) == ON));
        }
        sent.insert("styleOverrides".to_string(), self.look(of_the_bot));
        sent
    }

    /// A plain announcement keeps the whole look of the bot and not nothing: the
    /// settings of the server lie under what a contest keeps.
    fn look(&self, of_the_bot: &Value) -> Value {
        match field_text(&self.form, "lookSource") {
            "server" => json!({}),
            "custom" => Value::Object(look_written(&self.form)),
            _ => {
                let look = LOOK.iter();
                let look = look.map(|name| (ToString::to_string(&name), of_the_bot[*name].clone()));
                Value::Object(look.collect())
            }
        }
    }
}

impl RuniqueForm for GiveawayTemplate {
    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn customize(form: &mut Forms) {
        as_typed(form, &TEXTS);
        for name in NUMBERS {
            form.field_required(name, false);
        }
        for (_, column) in TOGGLES {
            toggle(form, column);
        }
        toggle(form, USES_REWARDS);
        as_typed(form, &[CONDITIONS]);
        as_typed(form, &CHOICES);
        as_typed(form, &LOOK);
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        name_field_as(form, CONDITIONS, "conditions");
    }
}
