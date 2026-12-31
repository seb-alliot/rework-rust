//! The labels of a domain written in another alphabet, which machines write `xn--…`.
// RFC 3492, with the names it gives to its numbers.
const BASE: u32 = 36;
const TMIN: u32 = 1;
const TMAX: u32 = 26;
const SKEW: u32 = 38;
const DAMP: u32 = 700;
const FIRST_BIAS: u32 = 72;
const FIRST_CODE: u32 = 128;

/// The label as people read it.
pub(super) fn readable(label: &str) -> String {
    let read = label.strip_prefix("xn--").and_then(decoded);
    read.unwrap_or_else(|| label.to_string())
}

/// `None` for what no label is written as.
fn decoded(written: &str) -> Option<String> {
    let (plain, coded) = written.rsplit_once('-').unwrap_or(("", written));
    let mut letters: Vec<char> = plain.chars().collect();
    let (mut code, mut at, mut bias) = (FIRST_CODE, 0_u32, FIRST_BIAS);
    let mut digits = coded.bytes().peekable();
    while digits.peek().is_some() {
        let (before, mut weight, mut step) = (at, 1_u32, BASE);
        loop {
            let digit = char::from(digits.next()?).to_digit(BASE)?;
            // Letters come first there: `a` is 0 and `0` is 26.
            let digit = if digit < 10 { digit + 26 } else { digit - 10 };
            at = at.checked_add(digit.checked_mul(weight)?)?;
            let threshold = step.saturating_sub(bias).clamp(TMIN, TMAX);
            if digit < threshold {
                break;
            }
            weight = weight.checked_mul(BASE - threshold)?;
            step += BASE;
        }
        let count = u32::try_from(letters.len()).ok()? + 1;
        bias = next_bias(at - before, count, before == 0);
        code = code.checked_add(at / count)?;
        at %= count;
        letters.insert(usize::try_from(at).ok()?, char::from_u32(code)?);
        at += 1;
    }
    Some(letters.into_iter().collect())
}

fn next_bias(gap: u32, count: u32, is_first: bool) -> u32 {
    let mut gap = if is_first { gap / DAMP } else { gap / 2 };
    gap += gap / count;
    let mut step = 0;
    while gap > (BASE - TMIN) * TMAX / 2 {
        gap /= BASE - TMIN;
        step += BASE;
    }
    step + (BASE - TMIN + 1) * gap / (gap + SKEW)
}
