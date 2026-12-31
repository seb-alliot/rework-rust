//! The campaign, chapter by chapter (`buildCampaignView` of `rpgPanelService.ts`).
use base_discord::requests::messages::Embed;
use discord_game_screens::{
    GameIcons, GameText, Gauge, Panel, Rpg, Screen, Seat, View, icons::colors, lists::LONGEST_FIELD,
};
use discord_shared::screens::embeds;
use guild_progression::{
    objectives::campaign::{
        ShownStep, chapters::CHAPTERS, open, state, terms::Reward, total_steps,
    },
    players::Playing,
    refusals::Stopped,
};

pub struct CampaignScreen;

impl Screen for CampaignScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let name = seat.said("rpg_campaign_title");
        // A message already sent may lead here once the server closed it.
        if !seat.settings().campaign_enabled {
            let why = seat.said("rpg_err_campaign_closed");
            let embed = embeds::failure(seat.call.lang, &name, why).await;
            return Ok(Rpg::alone(seat, embed));
        }
        let caught_up = open(seat).await?.steps.len();
        let state = state(seat).await?;

        let whole = |count: usize| i64::try_from(count).unwrap_or(i64::MAX);
        let (done, total) = (whole(state.steps_done), whole(total_steps()));
        let gauge = seat.emojis.counted_gauge(done, total, Gauge::Xp);
        let progress = seat.said("rpg_campaign_field_progress");
        let mut embed = Embed {
            title: format!("{} {name}", seat.emojis.icon("rpgKey")),
            color: colors::HUB,
            ..Embed::default()
        };
        let Some(shown) = &state.under_way else {
            embed.description = Some(seat.said("rpg_campaign_finished"));
            embed.fields = vec![(progress, gauge, false)];
            return Ok(Rpg::alone(seat, embed));
        };

        let chapter = shown.chapter;
        let (number, count) = (state.chapter_number.to_string(), CHAPTERS.len().to_string());
        let values = [
            ("number", number.as_str()),
            ("total", count.as_str()),
            ("title", chapter.title),
        ];
        let heading = seat.said_with("rpg_campaign_chapter", &values);
        embed.description = Some(format!(
            "{} **{heading}**\n*{}*",
            chapter.emoji, chapter.intro
        ));
        let level = chapter.level_hint.to_string();
        let hint = seat.said_with("rpg_campaign_level_hint", &[("level", &level)]);
        let steps = shown.steps.iter().enumerate();
        let steps: Vec<String> = steps
            .map(|(at, step)| told(seat, step, at == shown.current))
            .collect();
        embed.fields = vec![
            (progress, format!("{gauge}\n{hint}"), false),
            (
                seat.said("rpg_campaign_field_steps"),
                steps.join("\n").shortened(LONGEST_FIELD),
                false,
            ),
        ];
        if let Some(step) = shown.steps.get(shown.current) {
            let next = seat.said("rpg_campaign_field_next_reward");
            embed.fields.push((next, seat.promise(&step.reward), true));
        }
        let last = seat.said("rpg_campaign_field_chapter_reward");
        embed.fields.push((last, seat.promise(&shown.reward), true));
        // Opening it may take several steps at once: it is said, or the screen would seem to
        // jump ahead by itself.
        if caught_up > 0 {
            let count = caught_up.to_string();
            embed.footer = Some(seat.said_with("rpg_campaign_caught_up", &[("count", &count)]));
        }
        Ok(Rpg::alone(seat, embed))
    }
}

trait CampaignTexts {
    /// A reward in one line.
    fn promise(&self, reward: &Reward) -> String;
}

impl CampaignTexts for Seat<'_> {
    fn promise(&self, reward: &Reward) -> String {
        let icon = |name: &str| self.emojis.icon(name);
        let mut parts = format!(
            "{} **{}** · {} **{}** XP",
            icon("coins"),
            reward.coins,
            icon("rpgXp"),
            reward.xp
        );
        if let Some(item) = reward.item {
            parts.push_str(&format!(" · {} **{item}**", icon("rpgBag")));
        }
        self.said_with("rpg_campaign_reward", &[("parts", &parts)])
    }
}

/// A step; its story is only told while it is the one under way.
fn told(seat: &Seat<'_>, shown: &ShownStep, is_current: bool) -> String {
    let step = shown.step;
    if shown.is_done {
        return format!("✅ ~~{}~~", step.title);
    }
    if !is_current {
        return format!("⬜ **{}**", step.title);
    }
    let (counter, target) = (i64::from(shown.counter), i64::from(shown.target));
    let gauge = seat.emojis.counted_gauge(counter, target, Gauge::Xp);
    format!("▶️ **{}**\n*{}*\n{gauge}", step.title, step.narration)
}
