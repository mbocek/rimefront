use bevy::prelude::*;

use serde::{Deserialize, Serialize};

use crate::i18n::{tr, tr_fmt};
use crate::sim::catalog::{BuildingKind, Team, UnitKind};
use crate::sim::combat::DamageDealt;
use crate::sim::components::{Building, Harvester};
use crate::sim::cues::{Sound, SoundCue};
use crate::sim::economy::Economies;
use crate::sim::eras::Era;
use crate::sim::player_commands::LocalTeam;
use crate::sim::production::{BuildItem, EnqueueRefusal};
use crate::sim::sides::{PerSide, Sides};
use crate::sim::veterancy::Rank;

const MESSAGE_LIFETIME_SECS: f32 = 4.0;
/// A mission's own messages carry orders and warnings, so they stay long enough to be read in a fight.
const MISSION_MESSAGE_LIFETIME_SECS: f32 = 12.0;
const MAX_VISIBLE_MESSAGES: usize = 4;
const ATTACK_WARNING_COOLDOWN_SECS: f32 = 12.0;

/// Where the latest attack on the local side was reported, for the jump-to-alert key.
#[derive(Resource, Default)]
pub struct LastAlert(pub Option<Vec3>);

/// How much a line asks of the player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Urgency {
    /// Something to act on or answer, shown at the top of the battlefield.
    Pressing,
    /// Good to know, shown small in the corner.
    Routine,
}

struct Line {
    message: String,
    remaining_secs: f32,
    urgency: Urgency,
    /// How many units the line reports promoted; zero for any other line.
    promotions: u32,
}

/// Short status lines for the player.
#[derive(Resource, Default)]
pub struct Notifications {
    lines: Vec<Line>,
}

impl Notifications {
    pub fn push(&mut self, message: impl Into<String>) {
        self.push_line(message.into(), MESSAGE_LIFETIME_SECS, Urgency::Pressing, 0);
    }

    pub fn push_mission_message(&mut self, message: impl Into<String>) {
        self.push_line(
            message.into(),
            MISSION_MESSAGE_LIFETIME_SECS,
            Urgency::Pressing,
            0,
        );
    }

    pub fn push_routine(&mut self, message: impl Into<String>) {
        self.push_line(message.into(), MESSAGE_LIFETIME_SECS, Urgency::Routine, 0);
    }

    /// Promotions come in bursts, so while one is on show the next only raises its count.
    fn push_promotion(&mut self, message: String) {
        let already = self
            .lines
            .iter()
            .position(|line| line.promotions > 0)
            .map_or(0, |index| self.lines.remove(index).promotions);
        let promotions = already + 1;
        let message = if promotions > 1 {
            tr_fmt("{} units promoted", &[&promotions])
        } else {
            message
        };
        self.push_line(message, MESSAGE_LIFETIME_SECS, Urgency::Routine, promotions);
    }

    fn push_line(
        &mut self,
        message: String,
        lifetime_secs: f32,
        urgency: Urgency,
        promotions: u32,
    ) {
        self.lines.retain(|line| line.message != message);
        self.lines.push(Line {
            message,
            remaining_secs: lifetime_secs,
            urgency,
            promotions,
        });
        let alike = |line: &Line| line.urgency == urgency;
        if self.lines.iter().filter(|line| alike(line)).count() > MAX_VISIBLE_MESSAGES
            && let Some(oldest) = self.lines.iter().position(alike)
        {
            self.lines.remove(oldest);
        }
    }

    pub fn visible(&self) -> impl Iterator<Item = (&str, f32)> {
        self.lines.iter().map(Line::shown)
    }

    pub fn visible_of(&self, urgency: Urgency) -> impl Iterator<Item = (&str, f32)> {
        self.lines
            .iter()
            .filter(move |line| line.urgency == urgency)
            .map(Line::shown)
    }

    fn age(&mut self, dt: f32) {
        for line in &mut self.lines {
            line.remaining_secs -= dt;
        }
        self.lines.retain(|line| line.remaining_secs > 0.0);
    }
}

impl Line {
    /// The text and how opaque it is; a line fades out at its end.
    fn shown(&self) -> (&str, f32) {
        (self.message.as_str(), (self.remaining_secs / 0.6).min(1.0))
    }
}

/// Something a side is told; the game of the player on that side puts it in words and sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum SideNews {
    Finished(BuildItem),
    Promoted(UnitKind, Rank),
    Captured(BuildingKind),
    CapturedByEnemy(BuildingKind),
    Repaired(BuildingKind),
    RepairStarted,
    StructureSold,
    CargoSold,
    Refused(EnqueueRefusal),
    NoMine,
    /// An order against a side whose player is away, which the shelter turned down.
    Sheltered,
    /// A new crystal deposit appeared somewhere in the world.
    CrystalSurfaced,
    /// A unit is finished but waits: the side has as many units as a world allows.
    UnitLimitReached,
    BaseUnderAttack,
    HarvesterUnderAttack,
    LowPower,
    /// Another side asks for an alliance; offering one back seals it.
    AllianceOffered(Team),
    AllianceFormed(Team),
    /// The two sides are no longer allies.
    AllianceLeft(Team),
    /// The player came back to a world after being away.
    WelcomeBack(AwayReport),
    /// A new age has begun: its army is built from now on, and the old one can be promoted.
    AgeTurned(Era),
    /// What a world promoted of the side by itself when the age turned: everything for free for a side that
    /// arrived late in the age, or what its credits paid for while its player was away.
    PromotedWithTheAge {
        promoted: u32,
        unpromoted: u32,
    },
    /// The world is in its finale: no new alliances until it ends.
    AlliancesClosed,
    /// An alliance would hold more sides than the world allows, this many.
    AllianceTooLarge(u32),
}

/// How long a player was away from a world and what their side lost meanwhile; the losses are `None` when the
/// world was restarted while they were away and did not keep count.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct AwayReport {
    pub minutes: u32,
    pub losses: Option<AwayLosses>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct AwayLosses {
    pub structures: u32,
    pub units: u32,
}

impl AwayReport {
    fn message(self) -> String {
        let hours = self.minutes / 60;
        let away = if hours > 0 {
            tr_fmt("{} h {} min", &[&hours, &(self.minutes % 60)])
        } else {
            tr_fmt("{} min", &[&self.minutes])
        };
        match self.losses {
            Some(AwayLosses {
                structures: 0,
                units: 0,
            }) => tr_fmt("Welcome back after {}: nothing was lost", &[&away]),
            Some(lost) => tr_fmt(
                "Welcome back after {}: lost {} structures and {} units",
                &[&away, &lost.structures, &lost.units],
            ),
            None => tr_fmt("Welcome back after {}", &[&away]),
        }
    }
}

impl SideNews {
    pub fn message(self) -> Option<String> {
        let name = |kind: BuildingKind| tr(kind.spec().name);
        Some(match self {
            SideNews::Finished(BuildItem::Structure(_)) => tr("Construction complete").into(),
            SideNews::Finished(BuildItem::Unit(kind)) => {
                tr_fmt("{} ready", &[&tr(kind.spec().name)])
            }
            SideNews::Finished(BuildItem::Research(upgrade)) => {
                tr_fmt("Research complete: {}", &[&tr(upgrade.spec().name)])
            }
            SideNews::Promoted(kind, rank) => {
                tr_fmt("{} promoted to {}", &[&tr(kind.spec().name), &rank.name()])
            }
            SideNews::Captured(kind) => tr_fmt("{} captured", &[&name(kind)]),
            SideNews::CapturedByEnemy(kind) => tr_fmt("{} captured by the enemy", &[&name(kind)]),
            SideNews::Repaired(kind) => tr_fmt("{} repaired", &[&name(kind)]),
            SideNews::Refused(refusal) => refusal.message(),
            SideNews::NoMine => tr("No mine: the cell has one or the credits ran out").into(),
            SideNews::Sheltered => tr("Its player is away: it cannot be attacked now").into(),
            SideNews::CrystalSurfaced => {
                tr("New crystal has surfaced somewhere in the world").into()
            }
            SideNews::UnitLimitReached => {
                tr("Unit limit reached: lose units to deploy more").into()
            }
            SideNews::BaseUnderAttack => tr("Our base is under attack!").into(),
            SideNews::HarvesterUnderAttack => tr("Our harvester is under attack!").into(),
            SideNews::LowPower => tr("Low power - production slowed").into(),
            SideNews::AllianceOffered(team) => tr_fmt("{} offers an alliance", &[&team.name()]),
            SideNews::AllianceFormed(team) => tr_fmt("Allied with {}", &[&team.name()]),
            SideNews::AllianceLeft(team) => tr_fmt("No longer allied with {}", &[&team.name()]),
            SideNews::AlliancesClosed => {
                tr("The finale has begun: no new alliances until the world ends").into()
            }
            SideNews::AllianceTooLarge(most) => tr_fmt(
                "An alliance may hold at most {} sides in this world",
                &[&most],
            ),
            SideNews::WelcomeBack(report) => report.message(),
            SideNews::PromotedWithTheAge {
                promoted,
                unpromoted: 0,
            } => tr_fmt(
                "{} of your units and defences were promoted into the new age",
                &[&promoted],
            ),
            SideNews::PromotedWithTheAge {
                promoted,
                unpromoted,
            } => tr_fmt(
                "{} of your units and defences were promoted into the new age, {} more were too dear",
                &[&promoted, &unpromoted],
            ),
            SideNews::AgeTurned(era) => tr_fmt(
                "A new age begins: {}. Promote your army and defences",
                &[&era.label()],
            ),
            SideNews::Finished(BuildItem::Promotion { into, .. }) => {
                tr_fmt("Promoted to {}", &[&tr(into.spec().name)])
            }
            SideNews::Finished(BuildItem::Fortification { into, .. }) => {
                tr_fmt("Promoted to {}", &[&tr(into.spec().name)])
            }
            SideNews::RepairStarted | SideNews::StructureSold | SideNews::CargoSold => return None,
        })
    }

    pub fn sound(self) -> Option<Sound> {
        Some(match self {
            SideNews::Finished(BuildItem::Structure(_)) => Sound::ConstructionComplete,
            SideNews::Finished(BuildItem::Research(_)) => Sound::ResearchComplete,
            SideNews::Finished(BuildItem::Unit(_)) => Sound::UnitReady,
            SideNews::Finished(BuildItem::Promotion { .. } | BuildItem::Fortification { .. }) => {
                Sound::UnitPromoted
            }
            SideNews::AgeTurned(_) => Sound::BaseAlert,
            SideNews::PromotedWithTheAge { .. } => Sound::UnitPromoted,
            SideNews::AlliancesClosed | SideNews::AllianceTooLarge(_) => Sound::UiError,
            SideNews::Promoted(..) => Sound::UnitPromoted,
            SideNews::Captured(_) => Sound::StructureCaptured,
            SideNews::CapturedByEnemy(_) => Sound::StructureLost,
            SideNews::Repaired(_) | SideNews::RepairStarted => Sound::RepairStarted,
            SideNews::StructureSold => Sound::StructureSold,
            SideNews::CargoSold => Sound::Credits,
            SideNews::BaseUnderAttack => Sound::BaseAlert,
            SideNews::HarvesterUnderAttack => Sound::HarvesterAlert,
            SideNews::LowPower => Sound::PowerDown,
            SideNews::Refused(_)
            | SideNews::NoMine
            | SideNews::Sheltered
            | SideNews::CrystalSurfaced
            | SideNews::UnitLimitReached
            | SideNews::AllianceOffered(_)
            | SideNews::AllianceFormed(_)
            | SideNews::AllianceLeft(_)
            | SideNews::WelcomeBack(_) => {
                return None;
            }
        })
    }

    fn urgency(self) -> Urgency {
        match self {
            SideNews::Finished(_)
            | SideNews::Promoted(..)
            | SideNews::Repaired(_)
            | SideNews::CrystalSurfaced => Urgency::Routine,
            _ => Urgency::Pressing,
        }
    }

    fn is_alarm(self) -> bool {
        matches!(
            self,
            SideNews::BaseUnderAttack | SideNews::HarvesterUnderAttack
        )
    }
}

/// News for one side; `at` is where it happened, for the news whose sound comes from a place.
#[derive(Message, Clone, Copy, Debug)]
pub struct News {
    pub team: Team,
    pub news: SideNews,
    pub at: Option<Vec3>,
}

impl News {
    pub fn to(team: Team, news: SideNews) -> Self {
        Self {
            team,
            news,
            at: None,
        }
    }

    pub fn at(team: Team, news: SideNews, at: Vec3) -> Self {
        Self {
            team,
            news,
            at: Some(at),
        }
    }
}

/// The local side's news becomes the lines at the top of the battlefield and the sounds with them.
pub fn tell_local_side(
    local: Res<LocalTeam>,
    time: Res<Time>,
    mut news: MessageReader<News>,
    mut notifications: ResMut<Notifications>,
    mut cues: MessageWriter<SoundCue>,
    mut alert: ResMut<LastAlert>,
) {
    notifications.age(time.delta_secs());
    for told in news.read().filter(|told| told.team == local.0) {
        if let Some(message) = told.news.message() {
            match (told.news, told.news.urgency()) {
                (SideNews::Promoted(..), _) => notifications.push_promotion(message),
                (_, Urgency::Routine) => notifications.push_routine(message),
                (_, Urgency::Pressing) => notifications.push(message),
            }
        }
        if let Some(sound) = told.news.sound() {
            cues.write(match (told.at, told.news.is_alarm()) {
                (Some(at), false) => SoundCue::at(sound, at),
                _ => SoundCue::interface(sound),
            });
        }
        if told.news.is_alarm() {
            alert.0 = told.at;
        }
    }
}

#[derive(Default, Clone)]
pub struct BaseWatch {
    low_power: bool,
    warning_cooldown: f32,
    harvester_warning_cooldown: f32,
}

/// Warns every side of attacks on its base and harvesters, and of running short of power.
pub fn watch_bases(
    time: Res<Time>,
    sides: Res<Sides>,
    economies: Res<Economies>,
    mut news: MessageWriter<News>,
    mut watches: Local<PerSide<BaseWatch>>,
    mut hits: MessageReader<DamageDealt>,
    victims: Query<(&Transform, Has<Building>, Has<Harvester>)>,
) {
    let dt = time.delta_secs();
    for watch in watches.iter_mut() {
        watch.warning_cooldown -= dt;
        watch.harvester_warning_cooldown -= dt;
    }
    for hit in hits.read() {
        let Ok((transform, is_building, is_harvester)) = victims.get(hit.victim) else {
            continue;
        };
        let watch = watches.of_mut(hit.team);
        let warning = if is_building && watch.warning_cooldown <= 0.0 {
            watch.warning_cooldown = ATTACK_WARNING_COOLDOWN_SECS;
            SideNews::BaseUnderAttack
        } else if is_harvester && watch.harvester_warning_cooldown <= 0.0 {
            watch.harvester_warning_cooldown = ATTACK_WARNING_COOLDOWN_SECS;
            SideNews::HarvesterUnderAttack
        } else {
            continue;
        };
        news.write(News::at(hit.team, warning, transform.translation));
    }
    for team in sides.iter() {
        let low_power = economies.of(team).has_low_power();
        let watch = watches.of_mut(team);
        if low_power && !watch.low_power {
            news.write(News::to(team, SideNews::LowPower));
        }
        watch.low_power = low_power;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_of_promotions_is_one_line_and_leaves_warnings_alone() {
        let mut notifications = Notifications::default();
        notifications.push("Our base is under attack!");
        for unit in 0..6 {
            notifications.push_promotion(format!("Tank {unit} promoted"));
        }
        let of = |urgency| {
            notifications
                .visible_of(urgency)
                .map(|(line, _)| line.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(of(Urgency::Routine), ["6 units promoted"]);
        assert_eq!(of(Urgency::Pressing), ["Our base is under attack!"]);
    }
}
