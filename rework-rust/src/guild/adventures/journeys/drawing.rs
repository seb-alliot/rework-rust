//! Which event a journey runs into (`pickTravelEvent` of `economyService.ts`).
use entities_games::rpg_profile::Model as Player;
use guild_economy::adventure::adventure_events::ShownEvent;

/// The identifier of the event of the journey, among those of the server; `None` when there
/// is none to run into. Drawn from the character and the time they left.
// Bot: an event whose choices all ask for a higher level left every button greyed, and the
// journey never ended. Another one is then drawn, among those the player may answer.
pub(super) fn drawn<'a>(events: &[ShownEvent<'a>], traveller: &Player) -> Option<&'a str> {
    let mut playable: Vec<&ShownEvent<'a>> = events.iter().filter(|event| event.enabled).collect();
    playable.sort_unstable_by_key(|event| event.id);
    let left_at = traveller.travel_started_at;
    let left_at = left_at.map_or(0, |at| at.and_utc().timestamp_millis());
    let number = hashed(&format!("{}:{left_at}", traveller.id));
    let level = i64::from(traveller.level);
    let may_answer =
        |event: &ShownEvent<'_>| event.choices.iter().any(|choice| choice.min_level <= level);

    for must_be_answered in [false, true] {
        if must_be_answered {
            playable.retain(|event| may_answer(event));
        }
        // Far fewer events than a `u32` counts.
        let at = number.checked_rem(u32::try_from(playable.len()).ok()?)?;
        let event = playable.get(at as usize)?;
        if may_answer(event) {
            return Some(event.id);
        }
    }
    None
}

/// FNV-1a on 32 bits, as the TypeScript bot does it: both draw the same event for a journey
/// that began before the switch.
fn hashed(text: &str) -> u32 {
    text.bytes().fold(2_166_136_261, |hash: u32, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}
