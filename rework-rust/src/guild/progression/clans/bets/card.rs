//! What Discord shows of a bet: its message with what can be done, its outcome where the
//! server announces them, and the question asked to who settles it.
use runique::{prelude::*, translation::Lang};

use super::{
    INVITED, OPEN_TO_ALL, POOL, RESOLVED,
    rules::BY_SIDE,
    whole_bet::{WholeBet, engaged, engaged_by},
    words::Words,
};
use base_discord::requests::messages::{
    Embed, Message,
    action_card::{ActionCard, MenuAction, MenuGroup},
    components::{Button, Component, Style},
};
use base_writing::{
    bot_texts,
    format::iso_date,
    sent_values::{cut_text, length},
};
use entities_community_life::clan;
use entities_games::{clan_bet_participant as participant, clan_bet_side as side};

const DUEL: &str = "DUEL";
const LONGEST_FIELD: usize = 1024;
/// Kept for the line that counts what is missing.
const ROOM_FOR_COUNT: usize = 40;
const LONGEST_LABEL: usize = 80;
const BUTTONS_IN_ROW: usize = 5;

mod colors {
    pub const PRIMARY: u32 = 0x5865f2;
    pub const SUCCESS: u32 = 0x57f287;
    pub const WARNING: u32 = 0xfee75c;
    pub const DANGER: u32 = 0xed4245;
    pub const DARK: u32 = 0x2b2d31;
}

/// A bet about to be shown.
pub(super) struct Shown<'a> {
    whole: &'a WholeBet,
    clans: HashMap<String, String>,
    words: Words,
}

fn mention(user_id: &str) -> String {
    format!("<@{user_id}>")
}

/// The first lines that fit in a field, never cut, and how many are missing.
pub(super) fn fitting(lines: &[String], words: Words) -> Option<String> {
    let mut kept: Vec<String> = Vec::new();
    let mut used = 0;
    for line in lines {
        let size = length(line) + 1;
        if !kept.is_empty() && used + size > LONGEST_FIELD - ROOM_FOR_COUNT {
            break;
        }
        used += size;
        kept.push(line.clone());
    }
    let hidden = lines.len() - kept.len();
    if hidden > 0 {
        kept.push(words.say("and_more", &[("count", &ToString::to_string(&hidden))]));
    }
    (!kept.is_empty()).then(|| kept.join("\n"))
}

impl<'a> Shown<'a> {
    pub async fn of(db: &ADb, whole: &'a WholeBet, lang: Lang) -> Result<Self, DbErr> {
        let joined = whole.joined();
        let ids: HashSet<&str> = joined
            .iter()
            .filter_map(|one| one.clan_id.as_deref())
            .collect();
        let clans = if ids.is_empty() {
            Vec::new()
        } else {
            search!(clan::Entity => Id in (ids))
                .into_select()
                .select_only()
                .columns([clan::Column::Id, clan::Column::Name])
                .into_tuple::<(String, String)>()
                .all(db)
                .await?
        };
        Ok(Self {
            whole,
            clans: clans.into_iter().collect(),
            words: Words(lang),
        })
    }

    fn say(&self, name: &str, values: &[(&str, &str)]) -> String {
        self.words.say(name, values)
    }

    /// The state of the bet, and the color it gives the message.
    fn state(&self) -> (String, u32) {
        let bet = &self.whole.bet;
        let pot = self.words.number(self.whole.pot());
        match bet.status.as_str() {
            "PENDING" => {
                let time = ToString::to_string(&bet.expires_at.and_utc().timestamp());
                let expiry = self.say("expires", &[("time", &time)]);
                let awaited: Vec<String> = self
                    .whole
                    .invited()
                    .map(|one| mention(&one.user_id))
                    .collect();
                let said = if awaited.is_empty() {
                    self.say("status_open", &[("pot", &pot), ("expiry", &expiry)])
                } else {
                    let names = awaited.join(", ");
                    self.say("status_waiting", &[("names", &names), ("expiry", &expiry)])
                };
                (said, colors::WARNING)
            }
            "LOCKED" => (self.say("status_locked", &[]), colors::WARNING),
            "ACTIVE" => (self.say("status_active", &[("pot", &pot)]), colors::PRIMARY),
            RESOLVED => (self.winners(), colors::SUCCESS),
            // Without anyone behind it, nobody clicked: a season that ends, a sweep.
            "REFUNDED" if bet.resolved_by_id.is_some() => {
                (self.say("status_refunded_referee", &[]), colors::DARK)
            }
            "REFUNDED" => (self.say("refunded", &[]), colors::DARK),
            "DECLINED" => (self.say("status_declined", &[]), colors::DANGER),
            "CANCELLED" => (self.say("withdrawn", &[]), colors::DARK),
            "EXPIRED" => (self.say("status_expired", &[]), colors::DARK),
            other => (other.to_string(), colors::DARK),
        }
    }

    /// Who won, and what each really gained: the pot held their own stake too.
    fn winners(&self) -> String {
        let winning = self.whole.winning_side();
        let winners = winning.map(|side| self.whole.joined_on(side));
        let (Some(side), Some(winners)) = (winning, winners.filter(|all| !all.is_empty())) else {
            return self.say("status_resolved", &[]);
        };
        let lines = winners.iter().map(|one| {
            let gain = self.words.number(i64::from(one.payout) - engaged(one));
            let repaid = if one.debt_repaid > 0 {
                let amount = self.words.number(one.debt_repaid);
                self.say("repaid_note", &[("amount", &amount)])
            } else {
                String::new()
            };
            format!("{} · **+{gain}**{repaid}", mention(&one.user_id))
        });
        let lines = lines.collect::<Vec<_>>().join("\n");
        self.say("status_winner", &[("side", &side.label), ("lines", &lines)])
    }

    fn with_clan(&self, one: &participant::Model) -> String {
        let mention = mention(&one.user_id);
        match one.clan_id.as_ref().and_then(|id| self.clans.get(id)) {
            Some(clan) => format!("{mention} - *{clan}*"),
            None => mention,
        }
    }

    fn bettor(&self, one: &participant::Model) -> String {
        let mut line = self.with_clan(one);
        if one.debt > 0 {
            let amount = self.words.number(one.debt);
            line.push_str(&self.say("on_credit", &[("amount", &amount)]));
        }
        line
    }

    /// A side with its odds: they make an uneven bet readable, the side with fewer
    /// members pays more.
    fn side(&self, side: &side::Model) -> String {
        let joined = self.whole.joined_on(side);
        let seats = match side.capacity {
            Some(capacity) => format!(" ({}/{capacity})", joined.len()),
            None => format!(" ({})", joined.len()),
        };
        let at_stake = engaged_by(&joined);
        let odds = if at_stake > 0 && self.whole.bet.status != RESOLVED {
            let odds = self.whole.pot() as f64 / at_stake as f64;
            self.say("odds", &[("odds", &format!("{odds:.2}"))])
        } else {
            String::new()
        };
        let mut lines = vec![format!("**{}**{seats}{odds}", side.label)];
        lines.extend(joined.iter().map(|one| self.bettor(one)));
        for one in &self.whole.participants {
            if one.side_id == side.id && one.status == INVITED {
                lines.push(self.say("invited_pending", &[("user", &mention(&one.user_id))]));
            }
        }
        if lines.len() == 1 {
            lines.push(self.say("nobody_yet", &[]));
        }
        self.lines(&lines)
    }

    fn lines(&self, lines: &[String]) -> String {
        fitting(lines, self.words).unwrap_or_else(|| self.say("none", &[]))
    }

    /// The seats of a pool are all alike: only who bet counts.
    fn pool(&self) -> String {
        let bet = &self.whole.bet;
        let joined = self.whole.joined();
        let mut lines: Vec<String> = joined
            .iter()
            .map(|one| {
                let has_won = bet.winning_side_id.as_ref() == Some(&one.side_id);
                let crown = if has_won { "🏆 " } else { "" };
                format!("{crown}{}", self.bettor(one))
            })
            .collect();
        if lines.is_empty() {
            lines.push(self.say("nobody_yet", &[]));
        }
        let count = ToString::to_string(&joined.len());
        let seats = ToString::to_string(&self.whole.sides.len());
        let title = self.say("bettors", &[("count", &count), ("seats", &seats)]);
        format!("**{title}**\n{}", self.lines(&lines))
    }

    fn shape(&self) -> String {
        let bet = &self.whole.bet;
        let access = if bet.access == OPEN_TO_ALL {
            "access_open"
        } else {
            "access_invite"
        };
        let shape = match bet.shape.as_str() {
            POOL => "shape_pool",
            "TEAMS" => "shape_teams",
            _ => "shape_duel",
        };
        self.say(shape, &[("access", &self.say(access, &[]))])
    }

    /// The message of the bet, `heading` above it.
    pub fn message(&self, heading: Option<String>) -> Message {
        let bet = &self.whole.bet;
        let (state, color) = self.state();
        let mut body = vec![state];
        if bet.shape == POOL {
            body.push(self.pool());
        } else {
            body.extend(self.whole.sides.iter().map(|side| self.side(side)));
        }
        let joined = self.whole.joined();
        let on_credit = joined.iter().map(|one| i64::from(Ord::max(0, one.debt)));
        let on_credit: i64 = on_credit.sum();
        if bet.status == "ACTIVE" && on_credit > 0 {
            let amount = self.words.number(on_credit);
            body.push(self.say("credit_body", &[("amount", &amount)]));
        }
        let stake = if bet.stake_mode == BY_SIDE {
            "stake_per_side"
        } else {
            "stake_per_member"
        };
        let pot = self.words.number(self.whole.pot());
        let season = ToString::to_string(&bet.season);
        let (buttons, menu) = self.actions();
        let card = ActionCard {
            color,
            title: self.say("embed_title", &[("subject", &bet.subject)]),
            body,
            image: None,
            facts: vec![
                self.say(stake, &[("stake", &self.words.number(bet.stake))]),
                self.say("meta_pot", &[("amount", &pot)]),
                self.shape(),
                self.say("meta_season", &[("season", &season)]),
                format!("<t:{}:R>", bet.created_at.and_utc().timestamp()),
            ],
            buttons,
            menu,
        };
        let mut message = Message::from(card);
        if let (Some(heading), Some(parts)) = (heading, message.components.as_mut()) {
            parts.insert(0, Component::text(heading));
        }
        message
    }

    /// What can be done. The menu is the same for all: the right to is read at the click.
    fn actions(&self) -> (Vec<Button>, Vec<MenuGroup>) {
        let bet = &self.whole.bet;
        let id = &bet.id;
        let group =
            |name: &str, actions| MenuGroup::new(bot_texts::said(self.words.0, name), actions);
        let referee = bot_texts::said(self.words.0, "action_access_referee");
        let void = MenuAction::dangerous(format!("bet:void:{id}"), self.say("btn_void", &[]))
            .described(referee.clone());
        match bet.status.as_str() {
            "ACTIVE" => {
                let resolve =
                    MenuAction::new(format!("bet:resolve:{id}"), self.say("btn_resolve", &[]));
                let staff = vec![resolve.described(referee), void];
                (Vec::new(), vec![group("action_menu_staff", staff)])
            }
            "PENDING" => {
                // On a challenge to someone, the author is the only one in: nobody may
                // leave, nor be opposed.
                let is_challenge = bet.shape == DUEL && bet.access != OPEN_TO_ALL;
                let mut author = Vec::new();
                if !is_challenge && self.whole.has_opposition() {
                    let label = self.say("btn_start", &[]);
                    author.push(MenuAction::new(format!("bet:start:{id}"), label));
                }
                let label = self.say("btn_cancel", &[]);
                author.push(MenuAction::dangerous(format!("bet:cancel:{id}"), label));
                let mut member = Vec::new();
                if !is_challenge {
                    let label = self.say("btn_leave", &[]);
                    member.push(MenuAction::new(format!("bet:leave:{id}"), label));
                }
                let menu = vec![
                    group("action_menu_author", author),
                    group("action_menu_member", member),
                    group("action_menu_staff", vec![void]),
                ];
                (self.ways_in(is_challenge), menu)
            }
            _ => (Vec::new(), Vec::new()),
        }
    }

    /// The buttons to come in, by the shape of the bet.
    fn ways_in(&self, is_challenge: bool) -> Vec<Button> {
        let WholeBet { bet, sides, .. } = self.whole;
        let id = &bet.id;
        let free = sides.iter().find(|side| self.whole.has_room(side));
        let button = |custom_id: String, name: &str| {
            Button::new(Style::Success, custom_id, self.say(name, &[])).disabled(free.is_none())
        };
        if is_challenge {
            let decline = self.say("btn_decline", &[]);
            return vec![
                Button::new(
                    Style::Success,
                    format!("bet:accept:{id}"),
                    self.say("btn_accept", &[]),
                )
                .with_emoji("✅"),
                Button::new(Style::Danger, format!("bet:decline:{id}"), decline).with_emoji("❌"),
            ];
        }
        if bet.shape == DUEL {
            let position = free.map_or(1, |side| side.position);
            let there = format!("bet:join:{id}:{position}");
            return vec![button(there, "btn_challenge").with_emoji("⚔️")];
        }
        if bet.shape == POOL {
            return vec![button(format!("bet:join:{id}:*"), "btn_join_bet").with_emoji("🎲")];
        }
        // Beyond two sides, the choice is made in a private answer.
        if sides.len() > 2 {
            return vec![button(format!("bet:pick:{id}"), "btn_join_bet")];
        }
        self.sides_to_join()
    }

    fn sides_to_join(&self) -> Vec<Button> {
        let id = &self.whole.bet.id;
        let buttons = self.whole.sides.iter().map(|side| {
            let label = self.say("btn_join_side", &[("side", &side.label)]);
            let there = format!("bet:join:{id}:{}", side.position);
            Button::new(Style::Success, there, cut_text(&label, LONGEST_LABEL))
                .disabled(!self.whole.has_room(side))
        });
        buttons.collect()
    }

    /// A button for each side, for the private answer.
    pub fn rows_of_sides(&self) -> Vec<Component> {
        let buttons = self.sides_to_join();
        let rows = buttons.chunks(BUTTONS_IN_ROW);
        rows.map(|row| Component::buttons(row.to_vec())).collect()
    }

    /// A line of the outcome: what one gains is exactly what the others lose.
    fn outcome_of(&self, one: &participant::Model, has_won: bool) -> String {
        let (sign, amount, note, noted) = if has_won {
            let gain = i64::from(one.payout) - engaged(one);
            ('+', gain, "line_repaid", one.debt_repaid)
        } else {
            ('-', engaged(one), "line_owed", one.debt)
        };
        let note = if noted > 0 {
            self.say(note, &[("amount", &self.words.number(noted))])
        } else {
            String::new()
        };
        let amount = self.words.number(amount);
        format!("{} · **{sign}{amount}**{note}", self.with_clan(one))
    }

    fn outcomes(
        &self,
        name: String,
        members: &[&participant::Model],
        has_won: bool,
    ) -> (String, String, bool) {
        let lines = members.iter().map(|one| self.outcome_of(one, has_won));
        let lines = lines.collect::<Vec<_>>().join("\n");
        let lines = if lines.is_empty() {
            self.say("none", &[])
        } else {
            cut_text(&lines, LONGEST_FIELD).to_string()
        };
        (name, lines, false)
    }

    /// What is said of the bet once it is over, with a button to its message.
    pub fn outcome(&self) -> Message {
        let bet = &self.whole.bet;
        let is_resolved = bet.status == RESOLVED;
        let pot = self.words.number(self.whole.pot());
        let mut fields = vec![
            ("Format".to_string(), self.shape(), true),
            (
                "Pot".to_string(),
                self.say("points", &[("amount", &pot)]),
                true,
            ),
        ];
        match self.whole.winning_side().filter(|_| is_resolved) {
            Some(winning) => {
                let mut losers = self.whole.joined();
                losers.retain(|one| one.side_id != winning.id);
                let winners = self.whole.joined_on(winning);
                let name = self.say("winners", &[("side", &winning.label)]);
                fields.push(self.outcomes(name, &winners, true));
                fields.push(self.outcomes(self.say("losers", &[]), &losers, false));
            }
            None => fields.push((
                self.say("outcome", &[]),
                self.say("outcome_refunded", &[]),
                false,
            )),
        }
        if let Some(referee) = &bet.resolved_by_id {
            fields.push((self.say("settled_by", &[]), mention(referee), true));
        }
        let (title, color) = if is_resolved {
            ("result_title", colors::SUCCESS)
        } else {
            ("voided_title", colors::DARK)
        };
        let season = ToString::to_string(&bet.season);
        let message = Message::embed(Embed {
            title: self.say(title, &[]),
            description: Some(format!("**{}**", bet.subject)),
            color,
            fields,
            footer: Some(self.say("footer", &[("season", &season), ("id", &bet.id)])),
            timestamp: bet.resolved_at.as_ref().map(iso_date).unwrap_or_default(),
            ..Embed::default()
        });
        match self.whole.link() {
            Some(link) => {
                let view = Button::link(link, self.say("btn_view", &[]));
                message.with_components(vec![Component::buttons(vec![view])])
            }
            None => message,
        }
    }

    /// The verdict, for the thread of the bet.
    pub fn verdict(&self) -> String {
        let Some(side) = self.whole.winning_side() else {
            return self.say("status_resolved", &[]);
        };
        let winners = self.whole.joined_on(side);
        let lines = winners.iter().map(|one| {
            let gain = self.words.number(i64::from(one.payout) - engaged(one));
            let user = mention(&one.user_id);
            self.say("thread_verdict_line", &[("user", &user), ("amount", &gain)])
        });
        let lines = lines.collect::<Vec<_>>().join("\n");
        self.say(
            "thread_verdict",
            &[("side", &side.label), ("lines", &lines)],
        )
    }
}
