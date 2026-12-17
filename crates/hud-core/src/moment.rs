//! The moment of a game that a preview shows.

use serde::{Deserialize, Serialize};

/// What's going on, as far as the HUD cares.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Moment {
    /// Who the player is.
    pub class: Class,
    /// Whether they're on RED.
    pub red: bool,
    /// Their health, if it isn't full.
    pub health: Option<i32>,
    /// Bullets that are loaded, or all of them if the weapon has no clip.
    pub ammo: Option<i32>,
    /// How full an Uber charge is, as a percentage.
    pub charge: Option<i32>,
    /// What kind of map it is.
    pub mode: Mode,
}

/// The nine classes.
#[allow(missing_docs)]
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Class {
    Scout,
    #[default]
    Soldier,
    Pyro,
    Demoman,
    Heavy,
    Engineer,
    Medic,
    Sniper,
    Spy,
}

/// Kinds of map that have their own things on screen.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// Control points.
    #[default]
    Points,
    /// Capture the Flag.
    Flag,
    /// Payload.
    Payload,
    /// Payload Race.
    PayloadRace,
    /// King of the Hill.
    KingOfTheHill,
    /// A tournament match that hasn't started.
    Tournament,
}

impl Class {
    /// What the game calls its pictures, its usual health, what's loaded and
    /// spare for its first weapon, and the file for its item meter.
    fn facts(self) -> (&'static str, i32, i32, Option<i32>, &'static str) {
        match self {
            Self::Scout => ("scout", 125, 6, Some(32), "_scout"),
            Self::Soldier => ("soldier", 200, 4, Some(20), "_particlecannon"),
            Self::Pyro => ("pyro", 175, 200, None, "_pyro"),
            Self::Demoman => ("demo", 175, 4, Some(16), "_demoman"),
            Self::Heavy => ("heavy", 300, 200, None, "_heavy"),
            Self::Engineer => ("engi", 125, 6, Some(32), "_engineer"),
            Self::Medic => ("medic", 150, 40, Some(150), "_organs"),
            Self::Sniper => ("sniper", 125, 25, None, "_sniperfocus"),
            Self::Spy => ("spy", 125, 6, Some(24), "_spy"),
        }
    }
}

impl Moment {
    /// The picture of the player's class.
    pub(crate) fn portrait(&self) -> String {
        let team = if self.red { "red" } else { "blue" };
        format!("../hud/class_{}{team}", self.class.facts().0)
    }

    /// Whether the weapon in hand has to be reloaded.
    pub(crate) fn has_clip(&self) -> bool {
        self.class.facts().3.is_some()
    }

    /// The file for the meter of one of this class's weapons.
    pub(crate) fn meter(&self) -> String {
        format!("resource/ui/huditemeffectmeter{}.res", self.class.facts().4)
    }

    /// The setting that holds a picture in this team's colours.
    pub(crate) fn team_picture(&self) -> &'static str {
        if self.red {
            "teambg_2"
        } else {
            "teambg_3"
        }
    }

    /// What the game would put in place of a blank like `%Health%`.
    pub(crate) fn blank(&self, name: &str) -> Option<String> {
        let (_, health, loaded, spare, _) = self.class.facts();
        let charge = self.charge.unwrap_or(80);
        Some(match name {
            "health" => self.health.unwrap_or(health).to_string(),
            "ammo" => self.ammo.unwrap_or(loaded).to_string(),
            "ammoinreserve" => spare?.to_string(),
            "charge" => charge.to_string(),
            "chargeamount" => format!("{charge}%"),
            _ => return None,
        })
    }
}
