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
    /// What they're holding that has a meter, if anything.
    pub holding: Holding,
    /// Whether they're aiming at someone, so the game shows who.
    pub aiming: bool,
    /// Whether they're a Spy in disguise.
    pub disguised: bool,
}

/// Things a player can hold that show a meter, by the file the game uses for
/// the meter. Weapons that share a meter share a file.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Holding {
    /// Nothing with a meter.
    #[default]
    Nothing,
    /// The plain meter: the Spy's cloak, the Sandman, the Buff Banner, Jarate.
    Plain,
    /// Bonk, Crit-a-Cola, Mad Milk and the Medi Gun.
    Scout,
    /// The Soda Popper and the Baby Face's Blaster.
    SodaPopper,
    /// The Flying Guillotine.
    Cleaver,
    /// The Cow Mangler.
    ParticleCannon,
    /// The Righteous Bison.
    RayGun,
    /// The Eyelander and the Air Strike.
    Demoman,
    /// A Demoman's shield, whose charge has a meter of its own.
    Shield,
    /// The flamethrowers.
    Pyro,
    /// The Thermal Thruster.
    RocketPack,
    /// The miniguns.
    Heavy,
    /// The Frontier Justice and the Manmelter.
    Engineer,
    /// The Pomson 6000.
    Pomson,
    /// The Vita-Saw.
    Organs,
    /// The Bazaar Bargain.
    Sniper,
    /// The Hitman's Heatmaker.
    SniperFocus,
    /// The Diamondback.
    Spy,
    /// The Spy-cicle.
    SpyKnife,
    /// The sappers.
    Sapper,
    /// Any weapon that counts a killstreak.
    Killstreak,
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
    /// Mann vs. Machine.
    MannVsMachine,
    /// Arena.
    Arena,
    /// PASS Time.
    PassTime,
    /// A Halloween map, with a boss and spells.
    Halloween,
    /// Robot Destruction.
    RobotDestruction,
    /// Player Destruction.
    PlayerDestruction,
}

impl Class {
    /// What the game calls its pictures, its usual health, and what's loaded
    /// and spare for its first weapon.
    fn facts(self) -> (&'static str, i32, i32, Option<i32>) {
        match self {
            Self::Scout => ("scout", 125, 6, Some(32)),
            Self::Soldier => ("soldier", 200, 4, Some(20)),
            Self::Pyro => ("pyro", 175, 200, None),
            Self::Demoman => ("demo", 175, 4, Some(16)),
            Self::Heavy => ("heavy", 300, 200, None),
            Self::Engineer => ("engi", 125, 6, Some(32)),
            Self::Medic => ("medic", 150, 40, Some(150)),
            Self::Sniper => ("sniper", 125, 25, None),
            Self::Spy => ("spy", 125, 6, Some(24)),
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
        let name = match self.holding {
            Holding::Nothing | Holding::Plain | Holding::Shield => "huditemeffectmeter",
            Holding::Scout => "huditemeffectmeter_scout",
            Holding::SodaPopper => "huditemeffectmeter_sodapopper",
            Holding::Cleaver => "huditemeffectmeter_cleaver",
            Holding::ParticleCannon => "huditemeffectmeter_particlecannon",
            Holding::RayGun => "huditemeffectmeter_raygun",
            Holding::Demoman => "huditemeffectmeter_demoman",
            Holding::Pyro => "huditemeffectmeter_pyro",
            Holding::RocketPack => "hudrocketpack",
            Holding::Heavy => "huditemeffectmeter_heavy",
            Holding::Engineer => "huditemeffectmeter_engineer",
            Holding::Pomson => "huditemeffectmeter_pomson",
            Holding::Organs => "huditemeffectmeter_organs",
            Holding::Sniper => "huditemeffectmeter_sniper",
            Holding::SniperFocus => "huditemeffectmeter_sniperfocus",
            Holding::Spy => "huditemeffectmeter_spy",
            Holding::SpyKnife => "huditemeffectmeter_spyknife",
            Holding::Sapper => "huditemeffectmeter_sapper",
            Holding::Killstreak => "huditemeffectmeter_killstreak",
        };
        format!("resource/ui/{name}.res")
    }

    /// The file a map of this kind usually gives for its score, if it has
    /// one of its own.
    pub(crate) fn objective(&self) -> Option<&'static str> {
        match self.mode {
            Mode::RobotDestruction => Some("resource/ui/hudobjectiverobotdestruction.res"),
            Mode::PlayerDestruction => Some("resource/ui/hudobjectiveplayerdestruction.res"),
            _ => None,
        }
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
        let (_, health, loaded, spare) = self.class.facts();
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
