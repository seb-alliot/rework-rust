//! The arithmetic of an A/B test, without database: what experimentation
//! tools show, brought down to what a Discord server can measure.
use std::f64::consts::SQRT_2;

use runique::prelude::Serialize;

/// A version wins with this chance to beat the control.
pub const DECISION_THRESHOLD: f64 = 0.95;
/// Nothing is concluded below this many measured newcomers in each version.
pub const SMALLEST_SAMPLE: i64 = 30;
/// The relative difference a test is sized to detect.
const SMALLEST_DIFFERENCE: f64 = 0.2;

/// How many newcomers were measured, and how many of them succeeded.
#[derive(Clone, Copy, Default)]
pub struct Measured {
    pub eligible: i64,
    pub success: i64,
}

impl Measured {
    pub fn rate(self) -> Option<f64> {
        (self.eligible != 0).then_some(self.success as f64 / self.eligible as f64)
    }
}

/// A version against the control.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    /// The relative difference: 0.12 is +12 %.
    pub uplift: Option<f64>,
    /// The probability that this version does better than the control.
    pub chance_to_beat: Option<f64>,
    /// The two-sided p-value of the two-proportion test.
    pub p_value: Option<f64>,
}

/// The cumulative distribution of the standard normal law, by Abramowitz and
/// Stegun's approximation (7.1.26): error under 1.5e-7.
pub fn normal_cdf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs() / SQRT_2);
    let polynomial = ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t
        + 0.254829592)
        * t;
    let y = 1.0 - polynomial * (-(x * x) / 2.0).exp();
    if x >= 0.0 {
        (1.0 + y) / 2.0
    } else {
        (1.0 - y) / 2.0
    }
}

/// Compares two proportions. The chance to beat the control follows the normal
/// approximation of the posterior beta laws, from a uniform prior.
pub fn compare(control: Measured, version: Measured) -> Comparison {
    if control.eligible == 0 || version.eligible == 0 {
        return Comparison {
            uplift: None,
            chance_to_beat: None,
            p_value: None,
        };
    }
    let (control_n, control_k) = (control.eligible as f64, control.success as f64);
    let (version_n, version_k) = (version.eligible as f64, version.success as f64);
    let control_rate = control_k / control_n;
    let version_rate = version_k / version_n;

    // The posterior Beta(k+1, n-k+1): its mean and its variance.
    let posterior = |n: f64, k: f64| {
        let (a, b) = (k + 1.0, n - k + 1.0);
        (a / (a + b), a * b / ((a + b).powi(2) * (a + b + 1.0)))
    };
    let (control_mean, control_variance) = posterior(control_n, control_k);
    let (version_mean, version_variance) = posterior(version_n, version_k);
    let chance_to_beat =
        normal_cdf((version_mean - control_mean) / (control_variance + version_variance).sqrt());

    let pooled = (control_k + version_k) / (control_n + version_n);
    let error = (pooled * (1.0 - pooled) * (1.0 / control_n + 1.0 / version_n)).sqrt();
    let p_value = (error != 0.0)
        .then(|| 2.0 * (1.0 - normal_cdf((version_rate - control_rate).abs() / error)));

    Comparison {
        uplift: (control_rate != 0.0).then_some((version_rate - control_rate) / control_rate),
        chance_to_beat: Some(chance_to_beat),
        p_value,
    }
}

/// The newcomers needed in each version to detect a relative difference of
/// 20 % from `control_rate`, with a 5 % risk and 80 % power. `None` when the
/// rate leaves nothing to detect.
pub fn sample_needed(control_rate: f64) -> Option<i64> {
    if control_rate <= 0.0 || control_rate >= 1.0 {
        return None;
    }
    const RISK: f64 = 1.959964;
    const POWER: f64 = 0.841621;
    let hoped = (control_rate * (1.0 + SMALLEST_DIFFERENCE)).min(0.999);
    let spread = control_rate * (1.0 - control_rate) + hoped * (1.0 - hoped);
    let needed = (RISK + POWER).powi(2) * spread / (hoped - control_rate).powi(2);
    Some(needed.ceil() as i64)
}
