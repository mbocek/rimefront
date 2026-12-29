use crate::level_events::LevelEvent;
use std::path::{Path, PathBuf};

use crate::world::map::set_map_size;
use crate::world::map_edits::{Brush, MapEdit, final_edits};
use crate::world::relief::{HeightEdit, Relief, shape_relief};
use crate::world::terrain::set_terrain_seed;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::i18n::{tr, tr_fmt};
use crate::sim::catalog::{Alliance, BuildingKind, Faction, Team, UnitKind};
use crate::sim::eras::{AgeSchedule, Era, UnitLine};
use crate::world::map::{MapSize, base_sites};
use crate::world::season::Season;
use crate::world::terrain::Landscape;

const CAMPAIGN_SOURCES: [&str; 20] = [
    include_str!("../../../assets/levels/01_bridgehead.json"),
    include_str!("../../../assets/levels/02_hold_the_ford.json"),
    include_str!("../../../assets/levels/03_iron_hammer.json"),
    include_str!("../../../assets/levels/04_three_fronts.json"),
    include_str!("../../../assets/levels/05_silent_takeover.json"),
    include_str!("../../../assets/levels/06_every_man_for_himself.json"),
    include_str!("../../../assets/levels/07_rotor_storm.json"),
    include_str!("../../../assets/levels/08_white_silence.json"),
    include_str!("../../../assets/levels/09_marksmen.json"),
    include_str!("../../../assets/levels/10_the_iron_tide.json"),
    include_str!("../../../assets/levels/11_red_ledger.json"),
    include_str!("../../../assets/levels/12_bunker_line.json"),
    include_str!("../../../assets/levels/13_rocket_rain.json"),
    include_str!("../../../assets/levels/14_salted_earth.json"),
    include_str!("../../../assets/levels/15_ghosts_in_the_pines.json"),
    include_str!("../../../assets/levels/16_laboratory_war.json"),
    include_str!("../../../assets/levels/17_thunder_run.json"),
    include_str!("../../../assets/levels/18_iron_lifeline.json"),
    include_str!("../../../assets/levels/19_hunting_season.json"),
    include_str!("../../../assets/levels/20_ghost_armour.json"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum BaseSite {
    SouthWest,
    NorthEast,
    NorthWest,
    SouthEast,
}

impl BaseSite {
    pub const ALL: [BaseSite; 4] = [
        BaseSite::SouthWest,
        BaseSite::NorthEast,
        BaseSite::NorthWest,
        BaseSite::SouthEast,
    ];

    pub fn origin(self) -> IVec2 {
        base_sites()[match self {
            BaseSite::SouthWest => 0,
            BaseSite::NorthEast => 1,
            BaseSite::NorthWest => 2,
            BaseSite::SouthEast => 3,
        }]
    }

    pub fn name(self) -> &'static str {
        match self {
            BaseSite::SouthWest => tr("South-west"),
            BaseSite::NorthEast => tr("North-east"),
            BaseSite::NorthWest => tr("North-west"),
            BaseSite::SouthEast => tr("South-east"),
        }
    }

    /// Which way units leave the base: towards the map centre.
    pub fn facing(self) -> f32 {
        match self {
            BaseSite::SouthWest | BaseSite::NorthWest => 0.0,
            BaseSite::NorthEast | BaseSite::SouthEast => std::f32::consts::PI,
        }
    }

    /// Direction (in cells) from the Command Center to where starting units gather.
    pub fn rally_offset(self) -> IVec2 {
        match self {
            BaseSite::SouthWest | BaseSite::NorthWest => IVec2::new(5, 1),
            BaseSite::NorthEast | BaseSite::SouthEast => IVec2::new(-3, 1),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
    Brutal,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Easy,
        Difficulty::Normal,
        Difficulty::Hard,
        Difficulty::Brutal,
    ];

    /// The personality a commander of this difficulty plays when the dice rolled `rolled`: Easy and Normal
    /// play the balanced way, since a rusher's early waves made Normal harder than it was before personalities
    /// (a passive player beaten in 5.0 minutes on average against 6.1, `tests/personalities.rs`).
    pub fn rolled_personality(self, rolled: Personality) -> Personality {
        match self {
            Difficulty::Easy | Difficulty::Normal => Personality::Balanced,
            Difficulty::Hard | Difficulty::Brutal => rolled,
        }
    }

    pub fn think_interval_secs(self) -> f32 {
        match self {
            Difficulty::Easy => 2.0,
            Difficulty::Normal => 1.0,
            // Thinking every 0.6 s made Hard lose to Normal 8:22 in the balance tournament; at 1 s it wins 18:8.
            Difficulty::Hard | Difficulty::Brutal => 1.0,
        }
    }

    /// Before the modern age a bigger first wave lost Hard more matches than it won, so there the
    /// difficulties attack as Normal does and differ in income; Easy keeps its small waves in antiquity,
    /// where they are what keeps it below Normal (docs/balance.md).
    fn attacking_in(self, era: Era) -> Difficulty {
        match (self, era) {
            (Difficulty::Easy, Era::Antiquity) => self,
            (_, era) if era < Era::Modern => Difficulty::Normal,
            _ => self,
        }
    }

    pub fn first_wave_size(self, era: Era) -> usize {
        match self.attacking_in(era) {
            Difficulty::Easy => 4,
            Difficulty::Normal => 6,
            Difficulty::Hard => 8,
            Difficulty::Brutal => 9,
        }
    }

    /// How long a commander leaves the other sides alone at the start, so a player still learning the game
    /// gets to build a base before the first wave.
    pub fn first_attack_after_secs(self) -> f32 {
        match self {
            Difficulty::Easy => 240.0,
            Difficulty::Normal => 180.0,
            Difficulty::Hard | Difficulty::Brutal => 0.0,
        }
    }

    /// The least time between two attack waves, so a player gets to rebuild after holding one.
    pub fn secs_between_waves(self) -> f32 {
        match self {
            Difficulty::Easy => 120.0,
            Difficulty::Normal => 75.0,
            Difficulty::Hard | Difficulty::Brutal => 0.0,
        }
    }

    /// The most fighting units Easy and Normal gather at home, a few beyond the next wave, so a quiet opening
    /// or a pause between waves does not end in one huge wave; `None` for no limit.
    pub fn army_at_home_limit(self, wave_size: usize) -> Option<usize> {
        match self {
            Difficulty::Easy => Some(wave_size + 1),
            Difficulty::Normal => Some(wave_size + 2),
            Difficulty::Hard | Difficulty::Brutal => None,
        }
    }

    /// How many more units each attack wave brings than the one before; Easy and Normal grow slowly so a
    /// player who is still learning gets to hold the later waves.
    pub fn wave_growth(self, era: Era) -> usize {
        match (self, self.attacking_in(era)) {
            (Difficulty::Easy | Difficulty::Normal, _) => 1,
            (_, Difficulty::Brutal) => 3,
            _ => 2,
        }
    }

    /// Multiplier on the credits a harvester delivers.
    pub fn income_rate(self) -> f32 {
        match self {
            Difficulty::Easy => 0.55,
            Difficulty::Normal => 0.7,
            Difficulty::Hard => 1.3,
            Difficulty::Brutal => 1.6,
        }
    }
}

/// How a computer commander likes to fight; `Balanced` is the commander every older level had.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Personality {
    #[default]
    Balanced,
    /// Attacks early and often with fast, cheap units.
    Rusher,
    /// Fortifies its base and strikes late with artillery behind the guns.
    Fortress,
    /// Goes for heavy armour as soon as it can.
    Armoured,
    /// Builds helipads early and fights from the air.
    AirPower,
}

impl Personality {
    pub const ALL: [Personality; 5] = [
        Personality::Balanced,
        Personality::Rusher,
        Personality::Fortress,
        Personality::Armoured,
        Personality::AirPower,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Personality::Balanced => crate::i18n::tr("Balanced"),
            Personality::Rusher => crate::i18n::tr("Rusher"),
            Personality::Fortress => crate::i18n::tr("Fortress"),
            Personality::Armoured => crate::i18n::tr("Armoured"),
            Personality::AirPower => crate::i18n::tr("Air power"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Objective {
    DestroyAllEnemies,
    DestroyCommandCenters,
    /// Own a Command Center that stands at an enemy base site.
    CaptureCommandCenter,
    Survive {
        minutes: f32,
    },
    ReachCredits {
        credits: i32,
    },
    /// A persistent world: nothing wins it, and a side is beaten only once nothing of it stands.
    World,
}

impl Objective {
    pub fn describe(self) -> String {
        match self {
            Objective::DestroyAllEnemies => tr("Destroy every enemy unit and structure").into(),
            Objective::DestroyCommandCenters => tr("Destroy all enemy headquarters").into(),
            Objective::CaptureCommandCenter => {
                tr("Capture an enemy headquarters with an engineer").into()
            }
            Objective::Survive { minutes } => {
                tr_fmt("Hold out for {} minutes", &[&format!("{minutes:.0}")])
            }
            Objective::ReachCredits { credits } => tr_fmt("Stockpile ${}", &[&credits]),
            Objective::World => tr("Hold your own in a world that goes on").into(),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ForceSetup {
    pub site: BaseSite,
    pub credits: i32,
    /// Structures besides the Command Center, placed automatically around it.
    pub buildings: Vec<BuildingKind>,
    pub units: Vec<UnitKind>,
}

impl Default for ForceSetup {
    fn default() -> Self {
        Self {
            site: BaseSite::SouthWest,
            credits: 5000,
            buildings: Vec::new(),
            units: vec![
                UnitKind::Rifleman,
                UnitKind::Rifleman,
                UnitKind::Rifleman,
                UnitKind::Scout,
                UnitKind::Tank,
            ],
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct EnemySetup {
    #[serde(flatten)]
    pub force: ForceSetup,
    pub difficulty: Difficulty,
    pub personality: Personality,
}

impl Default for EnemySetup {
    fn default() -> Self {
        Self {
            force: ForceSetup {
                site: BaseSite::NorthEast,
                ..default()
            },
            difficulty: Difficulty::Normal,
            personality: Personality::Balanced,
        }
    }
}

/// Everything that makes one mission: who fights where, with what, and how it is won.
#[derive(Resource, Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct LevelDefinition {
    pub name: String,
    pub briefing: String,
    /// Picks the variant of forests, rocks and crystal richness; the landscape itself is shared.
    pub map_seed: u64,
    pub player: ForceSetup,
    pub enemies: Vec<EnemySetup>,
    pub objective: Objective,
    /// Units and structures the mission allows; empty means everything.
    pub available_units: Vec<UnitKind>,
    pub available_buildings: Vec<BuildingKind>,
    /// Hide unexplored ground and unseen enemies.
    pub fog_of_war: bool,
    /// Walk the player through the basics step by step.
    pub tutorial: bool,
    pub alliance: Alliance,
    /// Older levels said `"free_for_all": true` for what is now `"alliance": "FreeForAll"`.
    #[serde(skip_serializing)]
    pub free_for_all: bool,
    pub landscape: Landscape,
    pub weather: Weather,
    pub season: Season,
    pub map_size: MapSize,
    /// Cells repainted in the map editor, applied over the generated landscape in order.
    pub map_edits: Vec<MapEdit>,
    /// The faction the player leads; every computer side fights for the other one.
    pub player_faction: Faction,
    /// Varies the river's course, the fords, the lake and the hills; none keeps the classic landscape.
    pub terrain_seed: Option<u64>,
    /// Hills to hide behind and fight from; the `Wilds` landscape has none.
    pub relief: Relief,
    /// Heights painted in the map editor over the generated ones.
    pub height_edits: Vec<HeightEdit>,
    pub events: Vec<LevelEvent>,
    /// Supply Depots, Field Hospitals and an Observation Post stand unclaimed on the map.
    pub neutral_sites: bool,
    /// The age whose army every side fields; the units and structures listed above stand for their lines.
    pub era: Era,
    /// A persistent world's ages turn on this schedule; `None` keeps `era` for good.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ages: Option<AgeSchedule>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Weather {
    #[default]
    Clear,
    Rain,
}

impl Default for LevelDefinition {
    fn default() -> Self {
        Self {
            name: "Skirmish".into(),
            briefing: "Destroy the Syndicate base.".into(),
            map_seed: 0x1a0_7de,
            player: ForceSetup::default(),
            enemies: vec![EnemySetup::default()],
            objective: Objective::DestroyAllEnemies,
            available_units: Vec::new(),
            available_buildings: Vec::new(),
            fog_of_war: true,
            tutorial: false,
            alliance: Alliance::CoalitionAgainstSyndicate,
            free_for_all: false,
            landscape: Landscape::River,
            weather: Weather::Clear,
            season: Season::Summer,
            map_size: MapSize::Standard,
            map_edits: Vec::new(),
            player_faction: Faction::Coalition,
            terrain_seed: None,
            relief: Relief::Gentle,
            height_edits: Vec::new(),
            events: Vec::new(),
            neutral_sites: false,
            era: Era::Modern,
            ages: None,
        }
    }
}

impl LevelDefinition {
    /// Winter freezes a battle's water; a world's seasons pass while units stand on it, so its water never
    /// freezes and no one is left on thawing ice.
    pub fn water_frozen(&self) -> bool {
        self.season == Season::Winter && self.objective != Objective::World
    }

    /// Sets the map size and landscape shape that every map query on this thread uses.
    pub fn shape_the_world(&self) {
        set_map_size(self.map_size);
        let wilds_seed = (self.landscape == Landscape::Wilds).then_some(self.map_seed);
        set_terrain_seed(self.terrain_seed.or(wilds_seed));
        let painted_crystals = final_edits(&self.map_edits)
            .into_iter()
            .filter(|edit| edit.brush == Brush::Crystal)
            .map(|edit| edit.cell);
        shape_relief(
            self.relief,
            self.landscape,
            self.terrain_seed.unwrap_or(self.map_seed),
            painted_crystals,
            &self.height_edits,
        );
    }

    pub fn faction_of(&self, team: Team) -> Faction {
        Faction::of(team, self.player_faction)
    }

    pub fn effective_alliance(&self) -> Alliance {
        if self.free_for_all {
            Alliance::FreeForAll
        } else {
            self.alliance
        }
    }

    /// Opponents in team order; a level lists at most three.
    pub fn opponents(&self) -> impl Iterator<Item = (Team, &EnemySetup)> {
        Team::OPPONENTS.into_iter().zip(self.enemies.iter())
    }

    pub fn force_of(&self, team: Team) -> Option<&ForceSetup> {
        if team == Team::Azure {
            return Some(&self.player);
        }
        self.opponents()
            .find(|(t, _)| *t == team)
            .map(|(_, enemy)| &enemy.force)
    }

    pub fn allows_unit(&self, kind: UnitKind) -> bool {
        kind.era() == self.era
            && (self.available_units.is_empty()
                || self
                    .available_units
                    .iter()
                    .any(|listed| listed.line() == kind.line()))
    }

    pub fn allows_building(&self, kind: BuildingKind) -> bool {
        if !kind.exists_in(self.era) {
            return false;
        }
        if kind == BuildingKind::Project {
            return self.objective == Objective::World;
        }
        kind == BuildingKind::CommandCenter
            || self.available_buildings.is_empty()
            || self
                .available_buildings
                .iter()
                .any(|&listed| listed.in_era(self.era) == Some(kind))
    }

    /// Problems that would make the level unplayable, in plain words; empty when it is fine.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.enemies.is_empty() || self.enemies.len() > Team::OPPONENTS.len() {
            problems.push(format!("needs 1 to {} enemies", Team::OPPONENTS.len()));
        }
        let mut sites = vec![self.player.site];
        for (_, enemy) in self.opponents() {
            if sites.contains(&enemy.force.site) {
                problems.push(format!("two sides start at {:?}", enemy.force.site));
            }
            sites.push(enemy.force.site);
        }
        if self.player.credits < 0 || self.enemies.iter().any(|enemy| enemy.force.credits < 0) {
            problems.push("credits cannot be negative".into());
        }
        for team in self.events.iter().flat_map(LevelEvent::teams) {
            if self.force_of(team).is_none() {
                problems.push(format!(
                    "an event involves {team:?}, who is not in this battle"
                ));
            }
        }
        problems
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LevelSource {
    Campaign(usize),
    Custom(PathBuf),
    Skirmish,
}

#[derive(Clone, Debug)]
pub struct LevelEntry {
    pub source: LevelSource,
    pub level: LevelDefinition,
}

/// The level the next match is built from.
#[derive(Resource, Clone, Debug, Default)]
pub struct ActiveLevel(pub LevelDefinition);

pub fn campaign() -> Vec<LevelEntry> {
    CAMPAIGN_SOURCES
        .iter()
        .enumerate()
        .map(|(index, json)| LevelEntry {
            source: LevelSource::Campaign(index),
            level: serde_json::from_str(json)
                .unwrap_or_else(|error| panic!("campaign level {index} is invalid: {error}")),
        })
        .collect()
}

/// Every readable, playable level in the custom levels directory, sorted by file name.
pub fn custom_levels(directory: &Path) -> Vec<LevelEntry> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| {
            let level: LevelDefinition =
                serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
            level.problems().is_empty().then_some(LevelEntry {
                source: LevelSource::Custom(path),
                level,
            })
        })
        .collect()
}

/// Writes the level as a new JSON file and returns its path.
pub fn save_custom_level(directory: &Path, level: &LevelDefinition) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(directory)?;
    let stem: String = level
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let path = (1..)
        .map(|n| directory.join(format!("{stem}_{n}.json")))
        .find(|candidate| !candidate.exists())
        .expect("an unused file name exists");
    let json = serde_json::to_string_pretty(level).map_err(std::io::Error::other)?;
    std::fs::write(&path, json)?;
    Ok(path)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TechLevel {
    Basic,
    Standard,
    Full,
}

impl TechLevel {
    pub fn label(self) -> &'static str {
        match self {
            TechLevel::Basic => tr("Basic (no heavy units)"),
            TechLevel::Standard => tr("Standard (no heaviest units)"),
            TechLevel::Full => tr("Full arsenal"),
        }
    }

    fn units(self) -> Vec<UnitKind> {
        match self {
            TechLevel::Basic => vec![
                UnitKind::Rifleman,
                UnitKind::Scout,
                UnitKind::Tank,
                UnitKind::Harvester,
            ],
            TechLevel::Standard => UnitKind::ALL
                .into_iter()
                .filter(|&k| !matches!(k.line(), UnitLine::Heavy | UnitLine::RocketArtillery))
                .collect(),
            TechLevel::Full => Vec::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObjectiveKind {
    Annihilate,
    Decapitate,
    Survive,
    Economy,
}

/// The choices of the quick-battle editor, turned into a level on demand.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct SkirmishOptions {
    pub enemies: usize,
    pub difficulty: Difficulty,
    pub credits: i32,
    pub objective: ObjectiveKind,
    pub tech: TechLevel,
    pub map_variant: u64,
    pub player_site: BaseSite,
    pub fog_of_war: bool,
    pub alliance: Alliance,
    pub landscape: Landscape,
    pub relief: Relief,
    pub weather: Weather,
    pub season: Season,
    pub map_size: MapSize,
    /// People in a network battle, the host included; the computer plays the other corners.
    pub network_players: usize,
    pub player_faction: Faction,
    pub neutral_sites: bool,
    /// `None` gives every commander its own, varied with the map.
    pub personality: Option<Personality>,
    pub era: Era,
}

impl Default for SkirmishOptions {
    fn default() -> Self {
        Self {
            enemies: 1,
            difficulty: Difficulty::Normal,
            credits: 5000,
            objective: ObjectiveKind::Annihilate,
            tech: TechLevel::Full,
            map_variant: 1,
            player_site: BaseSite::SouthWest,
            fog_of_war: true,
            alliance: Alliance::CoalitionAgainstSyndicate,
            landscape: Landscape::River,
            relief: Relief::Gentle,
            weather: Weather::Clear,
            season: Season::Summer,
            map_size: MapSize::Standard,
            network_players: 2,
            player_faction: Faction::Coalition,
            neutral_sites: true,
            personality: None,
            era: Era::Modern,
        }
    }
}

impl SkirmishOptions {
    /// Two against two needs every corner taken.
    fn enemy_count(&self) -> usize {
        if self.alliance == Alliance::TwoAgainstTwo {
            Team::OPPONENTS.len()
        } else {
            self.enemies.clamp(1, Team::OPPONENTS.len())
        }
    }

    fn mixed_personality(&self, commander: usize) -> Personality {
        let roll = self.map_variant as usize + commander * 2;
        Personality::ALL[roll % Personality::ALL.len()]
    }

    pub fn to_level(&self) -> LevelDefinition {
        let enemy_sites = BaseSite::ALL
            .into_iter()
            .filter(|&site| site != self.player_site);
        let enemies = enemy_sites
            .take(self.enemy_count())
            .enumerate()
            .map(|(index, site)| EnemySetup {
                force: ForceSetup {
                    site,
                    credits: self.credits,
                    ..default()
                },
                difficulty: self.difficulty,
                personality: self.personality.unwrap_or_else(|| {
                    self.difficulty
                        .rolled_personality(self.mixed_personality(index))
                }),
            })
            .collect();
        let objective = match self.objective {
            ObjectiveKind::Annihilate => Objective::DestroyAllEnemies,
            ObjectiveKind::Decapitate => Objective::DestroyCommandCenters,
            ObjectiveKind::Survive => Objective::Survive { minutes: 10.0 },
            ObjectiveKind::Economy => Objective::ReachCredits {
                credits: self.credits + 10_000,
            },
        };
        LevelDefinition {
            name: format!("Battle vs {} ({:?})", self.enemy_count(), self.difficulty),
            briefing: "A custom battle.".into(),
            map_seed: 0x1a0_7de + self.map_variant * 7919,
            player: ForceSetup {
                site: self.player_site,
                credits: self.credits,
                ..default()
            },
            enemies,
            objective,
            available_units: self.tech.units(),
            available_buildings: Vec::new(),
            fog_of_war: self.fog_of_war,
            tutorial: false,
            alliance: self.alliance,
            free_for_all: false,
            landscape: self.landscape,
            weather: self.weather,
            season: self.season,
            map_size: self.map_size,
            map_edits: Vec::new(),
            player_faction: self.player_faction,
            neutral_sites: self.neutral_sites,
            terrain_seed: None,
            relief: self.relief,
            height_edits: Vec::new(),
            events: Vec::new(),
            era: self.era,
            ages: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difficulties_attack_as_normal_before_the_modern_age_but_easy_in_antiquity() {
        let first_waves = |era| Difficulty::ALL.map(|difficulty| difficulty.first_wave_size(era));
        assert_eq!(first_waves(Era::Modern), [4, 6, 8, 9]);
        assert_eq!(first_waves(Era::Future), [4, 6, 8, 9]);
        assert_eq!(first_waves(Era::Industrial), [6, 6, 6, 6]);
        assert_eq!(first_waves(Era::Gunpowder), [6, 6, 6, 6]);
        assert_eq!(first_waves(Era::Antiquity), [4, 6, 6, 6]);
        assert_eq!(Difficulty::Brutal.wave_growth(Era::Industrial), 2);
        assert_eq!(Difficulty::Normal.wave_growth(Era::Modern), 1);
        assert_eq!(Difficulty::Brutal.wave_growth(Era::Modern), 3);
    }

    #[test]
    fn every_campaign_level_is_playable() {
        let missions = campaign();
        assert_eq!(missions.len(), CAMPAIGN_SOURCES.len());
        for mission in missions {
            assert!(
                mission.level.problems().is_empty(),
                "{}: {:?}",
                mission.level.name,
                mission.level.problems()
            );
            assert!(!mission.level.briefing.is_empty());
        }
    }

    #[test]
    fn skirmish_options_produce_valid_levels_for_every_enemy_count() {
        for enemies in 1..=3 {
            for player_site in BaseSite::ALL {
                let options = SkirmishOptions {
                    enemies,
                    player_site,
                    ..default()
                };
                let level = options.to_level();
                assert_eq!(level.enemies.len(), enemies);
                assert!(level.problems().is_empty(), "{:?}", level.problems());
            }
        }
    }

    #[test]
    fn broken_levels_are_reported() {
        let mut level = LevelDefinition::default();
        level.enemies[0].force.site = BaseSite::SouthWest;
        assert!(!level.problems().is_empty());
        level.enemies.clear();
        assert!(!level.problems().is_empty());
    }

    #[test]
    fn tech_restrictions_apply_to_units_but_never_to_the_command_center() {
        let level = LevelDefinition {
            available_units: vec![UnitKind::Rifleman],
            available_buildings: vec![BuildingKind::Barracks],
            ..default()
        };
        assert!(level.allows_unit(UnitKind::Rifleman) && !level.allows_unit(UnitKind::Tank));
        assert!(
            level.allows_building(BuildingKind::CommandCenter)
                && !level.allows_building(BuildingKind::Factory)
        );
    }

    #[test]
    fn custom_levels_round_trip_through_files() {
        let directory =
            std::env::temp_dir().join(format!("rimefront_levels_test_{}", std::process::id()));
        let level = SkirmishOptions {
            enemies: 2,
            ..default()
        }
        .to_level();
        let path = save_custom_level(&directory, &level).unwrap();
        std::fs::write(directory.join("broken.json"), "{ not json").unwrap();
        let loaded = custom_levels(&directory);
        assert_eq!(loaded.len(), 1, "broken files are skipped");
        assert_eq!(loaded[0].level, level);
        assert_eq!(loaded[0].source, LevelSource::Custom(path));
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
