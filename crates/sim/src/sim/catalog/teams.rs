use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// A side in the battle. The first four are the sides a level names; a world that players join has more.
/// Which side is played from this machine is `LocalTeam`, not necessarily `Team::Azure`.
#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Team(u8);

#[allow(non_upper_case_globals)]
impl Team {
    pub const Azure: Team = Team(0);
    pub const Crimson: Team = Team(1);
    pub const Amber: Team = Team(2);
    pub const Violet: Team = Team(3);

    /// The sides a level names, the one its player leads first.
    pub const ALL: [Team; 4] = [Team::Azure, Team::Crimson, Team::Amber, Team::Violet];
    pub const OPPONENTS: [Team; 3] = [Team::Crimson, Team::Amber, Team::Violet];
    pub const MOST: usize = u8::MAX as usize + 1;

    pub fn from_index(index: usize) -> Team {
        Team(u8::try_from(index).expect("at most Team::MOST sides"))
    }

    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    fn look(self) -> &'static SideLook {
        &SIDE_LOOKS[self.index() % SIDE_LOOKS.len()]
    }

    /// The name in the usual line-up, where the player leads the Coalition.
    pub fn name(self) -> String {
        self.name_in(Faction::default_of(self))
    }

    pub fn name_in(self, faction: Faction) -> String {
        if self == Team::Azure {
            return faction.name().to_string();
        }
        format!("{} {}", self.look().name, faction.name())
    }

    /// The colour its models' side-coloured surfaces take unless its player chose another.
    pub fn model_tint(self) -> Color {
        self.look().model_tint
    }

    pub fn ui_color(self) -> Color {
        self.look().color
    }

    /// How saved games, levels and the network name the side.
    fn key(self) -> String {
        match NAMED_SIDES.get(self.index()) {
            Some(name) => name.to_string(),
            None => format!("Side{}", self.0),
        }
    }

    fn from_key(key: &str) -> Option<Team> {
        if let Some(index) = NAMED_SIDES.iter().position(|name| *name == key) {
            return Some(Team::from_index(index));
        }
        key.strip_prefix("Side")?.parse().ok().map(Team)
    }
}

/// Saved games, levels and replays name the first side "Player", from before sides were named by colour.
const NAMED_SIDES: [&str; 4] = ["Player", "Crimson", "Amber", "Violet"];

struct SideLook {
    name: &'static str,
    color: Color,
    /// Linear, as the models' palettes are painted; the first four are the tints the models were once
    /// exported in, in tools/blender/rimefront_models/materials.py.
    model_tint: Color,
}

/// Sides past these take the same looks again, unless their players chose colours of their own.
const SIDE_LOOKS: [SideLook; 8] = [
    SideLook {
        name: "Azure",
        color: Color::srgb(0.25, 0.55, 1.0),
        model_tint: Color::linear_rgb(0.10, 0.30, 0.85),
    },
    SideLook {
        name: "Crimson",
        color: Color::srgb(1.0, 0.3, 0.25),
        model_tint: Color::linear_rgb(0.80, 0.12, 0.10),
    },
    SideLook {
        name: "Amber",
        color: Color::srgb(1.0, 0.62, 0.15),
        model_tint: Color::linear_rgb(0.95, 0.48, 0.06),
    },
    SideLook {
        name: "Violet",
        color: Color::srgb(0.72, 0.4, 1.0),
        model_tint: Color::linear_rgb(0.48, 0.16, 0.78),
    },
    SideLook {
        name: "Jade",
        color: Color::srgb(0.25, 0.85, 0.45),
        model_tint: Color::linear_rgb(0.05, 0.55, 0.22),
    },
    SideLook {
        name: "Rust",
        color: Color::srgb(0.75, 0.4, 0.2),
        model_tint: Color::linear_rgb(0.50, 0.20, 0.07),
    },
    SideLook {
        name: "Gold",
        color: Color::srgb(0.95, 0.85, 0.3),
        model_tint: Color::linear_rgb(0.85, 0.68, 0.08),
    },
    SideLook {
        name: "Rose",
        color: Color::srgb(1.0, 0.5, 0.75),
        model_tint: Color::linear_rgb(0.90, 0.32, 0.55),
    },
];

/// By name where people may read it (levels, saved games), by number in compact binary forms.
impl Serialize for Team {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() {
            serializer.serialize_str(&self.key())
        } else {
            serializer.serialize_u8(self.0)
        }
    }
}

impl<'de> Deserialize<'de> for Team {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        if !deserializer.is_human_readable() {
            return u8::deserialize(deserializer).map(Team);
        }
        let key = String::deserialize(deserializer)?;
        Team::from_key(&key)
            .ok_or_else(|| serde::de::Error::custom(format!("no side is called {key}")))
    }
}

/// A colour a player chose for their side's models, in sRGB, as it is saved and travels.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct SideColor(pub [u8; 3]);

impl SideColor {
    pub fn color(self) -> Color {
        let [red, green, blue] = self.0;
        Color::srgb_u8(red, green, blue)
    }

    /// How far apart two colours look, roughly: the squared distance of their sRGB values.
    pub fn distance(self, other: SideColor) -> u32 {
        self.0
            .iter()
            .zip(other.0)
            .map(|(&a, b)| (i32::from(a) - i32::from(b)).unsigned_abs().pow(2))
            .sum()
    }
}

/// The colours a player may choose for their side, far enough apart to tell sides by.
pub const SIDE_PALETTE: [(&str, SideColor); 12] = [
    ("Azure", SideColor([64, 140, 255])),
    ("Crimson", SideColor([220, 45, 40])),
    ("Amber", SideColor([245, 140, 20])),
    ("Violet", SideColor([150, 60, 210])),
    ("Jade", SideColor([20, 170, 90])),
    ("Rust", SideColor([150, 70, 30])),
    ("Gold", SideColor([230, 200, 40])),
    ("Rose", SideColor([240, 110, 170])),
    ("Teal", SideColor([20, 170, 180])),
    ("Lime", SideColor([140, 210, 40])),
    ("Slate", SideColor([110, 120, 140])),
    ("Ivory", SideColor([235, 235, 225])),
];

/// Whose armoury a team builds from; each side has units and structures the other cannot order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Faction {
    #[default]
    Coalition,
    Syndicate,
}

impl Faction {
    pub fn opposite(self) -> Faction {
        match self {
            Faction::Coalition => Faction::Syndicate,
            Faction::Syndicate => Faction::Coalition,
        }
    }

    /// The player leads the level's chosen faction and every computer side the other one.
    pub fn of(team: Team, player_faction: Faction) -> Faction {
        if team == Team::Azure {
            player_faction
        } else {
            player_faction.opposite()
        }
    }

    fn default_of(team: Team) -> Faction {
        Faction::of(team, Faction::default())
    }

    fn name(self) -> &'static str {
        match self {
            Faction::Coalition => "Coalition",
            Faction::Syndicate => "Syndicate",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Faction::Coalition => "COALITION",
            Faction::Syndicate => "SYNDICATE",
        }
    }
}

/// Which teams fight on the same side.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Alliance {
    /// The Syndicate commanders are allies against the Coalition.
    #[default]
    CoalitionAgainstSyndicate,
    FreeForAll,
    /// The Coalition and Amber against Crimson and Violet: with the default sites, the two western bases
    /// against the two eastern ones, each pair the mirror image of the other.
    TwoAgainstTwo,
}

impl Alliance {
    pub const ALL: [Alliance; 3] = [
        Alliance::CoalitionAgainstSyndicate,
        Alliance::FreeForAll,
        Alliance::TwoAgainstTwo,
    ];

    fn camp(self, team: Team) -> usize {
        match self {
            Alliance::CoalitionAgainstSyndicate => usize::from(team != Team::Azure),
            Alliance::FreeForAll => team.index(),
            Alliance::TwoAgainstTwo => usize::from(matches!(team, Team::Crimson | Team::Violet)),
        }
    }
}

/// Who fights whom in the current match: sides of one camp are allies, every other side an enemy.
#[derive(Resource, Clone, PartialEq, Eq, Debug)]
pub struct Diplomacy {
    /// Indexed by `Team::index`; a side past the end is a camp of its own.
    camps: Vec<usize>,
}

impl Diplomacy {
    pub fn of(alliance: Alliance) -> Self {
        Self {
            camps: Team::ALL.map(|team| alliance.camp(team)).to_vec(),
        }
    }

    fn camp(&self, team: Team) -> usize {
        let own_camp = Team::MOST + team.index();
        self.camps.get(team.index()).copied().unwrap_or(own_camp)
    }

    pub fn hostile(&self, team: Team, other: Team) -> bool {
        self.camp(team) != self.camp(other)
    }

    /// `team` leaves its camp for the camp of `ally`.
    pub fn join_camp_of(&mut self, team: Team, ally: Team) {
        let camp = self.camp(ally);
        self.cover(team);
        self.camps[team.index()] = camp;
    }

    /// `team` leaves its allies and stands alone.
    pub fn leave_camp(&mut self, team: Team) {
        self.cover(team);
        self.camps[team.index()] = Team::MOST + team.index();
    }

    /// The other sides in `team`'s camp, lowest first.
    pub fn allies_of(&self, team: Team) -> Vec<Team> {
        (0..self.camps.len())
            .map(Team::from_index)
            .filter(|&other| other != team && !self.hostile(team, other))
            .collect()
    }

    /// Every camp of more than one side, each lowest side first, the camps by their lowest side.
    pub fn alliances(&self) -> Vec<Vec<Team>> {
        let mut camps: Vec<Vec<Team>> = Vec::new();
        for team in (0..self.camps.len()).map(Team::from_index) {
            match camps.iter_mut().find(|camp| !self.hostile(camp[0], team)) {
                Some(camp) => camp.push(team),
                None => camps.push(vec![team]),
            }
        }
        camps.retain(|camp| camp.len() > 1);
        camps
    }

    /// Every side in a camp of its own, as in a free-for-all, then `team` and `allies` in one camp.
    pub fn with_allies(team: Team, allies: &[Team]) -> Self {
        let mut diplomacy = Self::of(Alliance::FreeForAll);
        for &ally in allies {
            diplomacy.join_camp_of(ally, team);
        }
        diplomacy
    }

    fn cover(&mut self, team: Team) {
        let own_camps = self.camps.len()..=team.index();
        self.camps.extend(own_camps.map(|index| Team::MOST + index));
    }
}

impl Default for Diplomacy {
    fn default() -> Self {
        Self::of(Alliance::default())
    }
}
