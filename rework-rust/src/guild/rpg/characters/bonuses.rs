//! What is added to a character for good, wherever it comes from:
//! enchantments, skill tree, village, title. They all share the same words, and
//! the same ceilings.

/// The shares go from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Bonuses {
    pub attack: f64,
    pub defense: f64,
    pub speed: f64,
    pub max_health: f64,
    pub attack_share: f64,
    pub defense_share: f64,
    pub speed_share: f64,
    pub max_health_share: f64,
    pub critical_chance: f64,
    pub armor_piercing: f64,
    pub damage_reduction: f64,
    pub lifesteal: f64,
    pub thorns: f64,
}

impl Bonuses {
    pub const NONE: Self = Self {
        attack: 0.0,
        defense: 0.0,
        speed: 0.0,
        max_health: 0.0,
        attack_share: 0.0,
        defense_share: 0.0,
        speed_share: 0.0,
        max_health_share: 0.0,
        critical_chance: 0.0,
        armor_piercing: 0.0,
        damage_reduction: 0.0,
        lifesteal: 0.0,
        thorns: 0.0,
    };

    /// Adds `more`, `times` times.
    pub fn add(&mut self, more: &Self, times: f64) {
        self.attack += more.attack * times;
        self.defense += more.defense * times;
        self.speed += more.speed * times;
        self.max_health += more.max_health * times;
        self.attack_share += more.attack_share * times;
        self.defense_share += more.defense_share * times;
        self.speed_share += more.speed_share * times;
        self.max_health_share += more.max_health_share * times;
        self.critical_chance += more.critical_chance * times;
        self.armor_piercing += more.armor_piercing * times;
        self.damage_reduction += more.damage_reduction * times;
        self.lifesteal += more.lifesteal * times;
        self.thorns += more.thorns * times;
    }
}
