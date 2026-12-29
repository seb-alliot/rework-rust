//! What the message of a bet becomes once it is called off, without its buttons, and
//! what is said where the outcomes of the bets are announced.
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{JOINED, refunds::CalledOff};
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component},
};
use base_writing::{
    format::{grouped_number, iso_date},
    sent_values::{cut_text, length},
};
use entities_community_life::clan;
use entities_games::{clan_bet_participant as participant, clan_bet_side as side};

const COLOR: u32 = 0x2b2d31;
/// The most a field of an embed holds, and a title.
const LONGEST_FIELD: usize = 1024;
const LONGEST_TITLE: usize = 256;
/// Kept for the line that counts what is missing.
const ROOM_FOR_COUNT: usize = 40;
/// A field for each side up to this many.
const MOST_SIDE_FIELDS: usize = 6;
const INVITED: &str = "INVITED";

struct Shown<'a> {
    called_off: &'a CalledOff,
    clans: HashMap<String, String>,
    lang: &'a Lang,
}

fn engaged(one: &participant::Model) -> i64 {
    i64::from(Ord::max(0, one.escrow)) + i64::from(Ord::max(0, one.debt))
}

impl Shown<'_> {
    /// The bot's text `key`, each `{name}` replaced.
    fn text(&self, key: &str, params: &[(&str, &str)]) -> String {
        let text = self.lang.get(&format!("bot.y4_clanBet_{key}")).to_string();
        params.iter().fold(text, |text, (name, value)| {
            text.replace(&format!("{{{name}}}"), value)
        })
    }

    fn number(&self, number: i64) -> String {
        grouped_number(number, self.lang.code())
    }

    /// Those with a stake, on `side` or on any.
    fn joined(&self, side: Option<&side::Model>) -> Vec<&participant::Model> {
        let everyone = self.called_off.participants.iter();
        everyone
            .filter(|one| one.status == JOINED && side.is_none_or(|side| one.side_id == side.id))
            .collect()
    }

    fn pot(&self, members: &[&participant::Model]) -> i64 {
        Iterator::sum(members.iter().map(|one| engaged(one)))
    }

    fn bettor(&self, one: &participant::Model) -> String {
        let mut line = format!("<@{}>", one.user_id);
        let clan = one.clan_id.as_ref().and_then(|id| self.clans.get(id));
        if let Some(clan) = clan {
            line.push_str(&format!(" - *{clan}*"));
        }
        if one.debt > 0 {
            let amount = self.number(i64::from(one.debt));
            line.push_str(&self.text("on_credit", &[("amount", &amount)]));
        }
        line
    }

    fn side(&self, side: &side::Model) -> String {
        let joined = self.joined(Some(side));
        let seats = match side.capacity {
            Some(capacity) => format!(" ({}/{capacity})", joined.len()),
            None => format!(" ({})", joined.len()),
        };
        let at_stake = self.pot(&joined);
        let odds = if at_stake > 0 {
            let odds = self.pot(&self.joined(None)) as f64 / at_stake as f64;
            self.text("odds", &[("odds", &format!("{odds:.2}"))])
        } else {
            String::new()
        };
        let mut lines: Vec<String> = joined.iter().map(|one| self.bettor(one)).collect();
        for one in &self.called_off.participants {
            if one.side_id == side.id && one.status == INVITED {
                let user = format!("<@{}>", one.user_id);
                lines.push(self.text("invited_pending", &[("user", &user)]));
            }
        }
        if lines.is_empty() {
            lines.push(self.text("nobody_yet", &[]));
        }
        format!("**{}**{seats}{odds}\n{}", side.label, lines.join("\n"))
    }

    /// The first lines that fit in a field, never cut, and how many are missing.
    fn fitting(&self, lines: &[String], between: &str) -> String {
        let mut kept: Vec<String> = Vec::new();
        let mut used = 0;
        for line in lines {
            let size = length(line) + length(between);
            if !kept.is_empty() && used + size > LONGEST_FIELD - ROOM_FOR_COUNT {
                break;
            }
            used += size;
            kept.push(line.clone());
        }
        let hidden = lines.len() - kept.len();
        if hidden > 0 {
            kept.push(self.text("and_more", &[("count", &ToString::to_string(&hidden))]));
        }
        if kept.is_empty() {
            return self.text("none", &[]);
        }
        kept.join(between)
    }

    fn format(&self) -> String {
        let bet = &self.called_off.bet;
        let access = if bet.access == "OPEN" {
            "access_open"
        } else {
            "access_invite"
        };
        let shape = match bet.shape.as_str() {
            "POOL" => "shape_pool",
            "TEAMS" => "shape_teams",
            _ => "shape_duel",
        };
        self.text(shape, &[("access", &self.text(access, &[]))])
    }

    /// Who bet: a pool counts its seats, all alike; the other bets show their sides.
    fn bettors(&self) -> Vec<(String, String, bool)> {
        let sides = &self.called_off.sides;
        if self.called_off.bet.shape == "POOL" {
            let players = self.joined(None);
            let mut lines: Vec<String> = players.iter().map(|one| self.bettor(one)).collect();
            if lines.is_empty() {
                lines.push(self.text("nobody_yet", &[]));
            }
            let count = ToString::to_string(&players.len());
            let seats = ToString::to_string(&sides.len());
            let name = self.text("bettors", &[("count", &count), ("seats", &seats)]);
            return vec![(name, self.fitting(&lines, "\n"), false)];
        }
        let shown: Vec<String> = sides.iter().map(|side| self.side(side)).collect();
        if shown.len() > MOST_SIDE_FIELDS {
            let name = self.text("field_sides", &[]);
            return vec![(name, self.fitting(&shown, "\n\n"), false)];
        }
        let shown = shown.iter().map(|side| {
            let side = cut_text(side, LONGEST_FIELD).to_string();
            ("\u{200b}".to_string(), side, false)
        });
        shown.collect()
    }

    fn embed(&self) -> Embed {
        let bet = &self.called_off.bet;
        let stake = if bet.stake_mode == "PER_SIDE" {
            "stake_per_side"
        } else {
            "stake_per_member"
        };
        let stake = self.text(stake, &[("stake", &self.number(i64::from(bet.stake)))]);
        let pot = self.number(self.pot(&self.joined(None)));
        let mut fields = vec![
            (self.text("field_stake", &[]), stake, true),
            (
                "Pot".to_string(),
                self.text("points", &[("amount", &pot)]),
                true,
            ),
            ("Format".to_string(), self.format(), true),
        ];
        fields.extend(self.bettors());
        let title = self.text("embed_title", &[("subject", &bet.subject)]);
        let season = ToString::to_string(&bet.season);
        Embed {
            title: cut_text(&title, LONGEST_TITLE).to_string(),
            description: Some(self.text("refunded", &[])),
            color: COLOR,
            fields,
            footer: Some(self.text("footer", &[("season", &season), ("id", &bet.id)])),
            timestamp: iso_date(&bet.created_at),
            ..Embed::default()
        }
    }
}

/// Says that `called_off` is, with a button to its message.
pub(super) fn announcement(called_off: &CalledOff, lang: &Lang) -> Message {
    let shown = Shown {
        called_off,
        clans: HashMap::new(),
        lang,
    };
    let bet = &called_off.bet;
    let pot = shown.number(shown.pot(&shown.joined(None)));
    let season = ToString::to_string(&bet.season);
    let embed = Embed {
        title: shown.text("voided_title", &[]),
        description: Some(format!("**{}**", bet.subject)),
        color: COLOR,
        fields: vec![
            ("Format".to_string(), shown.format(), true),
            (
                "Pot".to_string(),
                shown.text("points", &[("amount", &pot)]),
                true,
            ),
            (
                shown.text("outcome", &[]),
                shown.text("outcome_refunded", &[]),
                false,
            ),
        ],
        footer: Some(shown.text("footer", &[("season", &season), ("id", &bet.id)])),
        ..Embed::default()
    };
    let message = Message::embed(embed);
    let Some(message_id) = &bet.message_id else {
        return message;
    };
    let link = format!(
        "https://discord.com/channels/{}/{}/{message_id}",
        bet.guild_id, bet.channel_id
    );
    let view = Button::link(link, shown.text("btn_view", &[]));
    message.with_components(vec![Component::buttons(vec![view])])
}

pub(super) async fn written(
    db: &ADb,
    called_off: &CalledOff,
    lang: &Lang,
) -> Result<Message, DbErr> {
    let ids: HashSet<&str> = called_off
        .participants
        .iter()
        .filter_map(|one| one.clan_id.as_deref())
        .collect();
    let clans: Vec<(String, String)> = search!(clan::Entity => Id in (ids))
        .into_select()
        .select_only()
        .columns([clan::Column::Id, clan::Column::Name])
        .into_tuple()
        .all(db)
        .await?;
    let shown = Shown {
        called_off,
        clans: clans.into_iter().collect(),
        lang,
    };
    Ok(Message::embed(shown.embed()).with_components(Vec::new()))
}
