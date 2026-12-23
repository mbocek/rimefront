use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::app::i18n::{tr, tr_fmt};
use crate::app::settings::GameSettings;
use crate::net::network::NetSession;
use crate::sim::catalog::{ArmorClass, Team};
use crate::sim::components::{Building, Health, Selected, Unit};
use crate::sim::cues::{Sound, SoundCue};
use crate::sim::notifications::{LastAlert, Notifications};
use crate::sim::player_commands::{CommandQueue, GroundOrder, PlayerCommand};
use crate::sim::production::{Lane, Production};
use crate::sim::promotion::AgeTurned;
use crate::sim::structures::StructureOrderKind;
use crate::sim::support_powers::{SupportPower, SupportPowers};
use crate::sim::transport::Passengers;
use crate::ui::control_groups::ControlGroups;
use crate::ui::field_tips::TipPanel;
use crate::ui::key_bindings::{Action, KeyBindings};
use crate::ui::menu::MenuState;
use crate::ui::orders::produces_units;
use crate::ui::sidebar::UiFonts;
use crate::ui::theme::{ACCENT, BODY, FINE, FRAME_BRIGHT, GOOD, PANEL, TEXT_DIM, TEXT_MAIN};
use crate::ui::tutorial::Tutorial;
use crate::view::camera::RtsCamera;
use crate::view::local_view::LocalView;

const PANEL_WIDTH: f32 = 380.0;
/// Leaves the control-group bar in the top left corner uncovered.
const BELOW_GROUP_BAR: f32 = 64.0;
const DONE_FLASH_SECS: f32 = 1.2;
/// How far the map must be scrolled before the player has clearly found out how.
const SCROLLED_ENOUGH: f32 = 12.0;
/// A longer step in one frame is a jump to a place, not scrolling.
const LONGEST_SCROLL_STEP: f32 = 6.0;
const ZOOMED_ENOUGH: f32 = 3.0;
const TURNED_ENOUGH: f32 = 0.3;

/// One control the guide teaches, learned by using it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lesson {
    PlaceStructure,
    JumpToAlert,
    RepairStructure,
    ScrollMap,
    ZoomMap,
    TurnMap,
    SelectUnits,
    MoveUnits,
    AttackMove,
    BuildSomething,
    JumpHome,
    SaveGroup,
    RecallGroup,
    SetRally,
    QueueOrders,
    MoveTogether,
    Patrol,
    SetStance,
    StopUnits,
    LayMine,
    BoardCarrier,
    LeaveCarrier,
    CallSupport,
    Promote,
    QuickSave,
    ControlsHelp,
}

impl Lesson {
    /// In the order they are taught. The first three pass quickly, so they go ahead of whatever else is due.
    pub const ALL: [Lesson; 26] = [
        Lesson::PlaceStructure,
        Lesson::JumpToAlert,
        Lesson::RepairStructure,
        Lesson::ScrollMap,
        Lesson::ZoomMap,
        Lesson::TurnMap,
        Lesson::SelectUnits,
        Lesson::MoveUnits,
        Lesson::AttackMove,
        Lesson::BuildSomething,
        Lesson::JumpHome,
        Lesson::SaveGroup,
        Lesson::RecallGroup,
        Lesson::SetRally,
        Lesson::QueueOrders,
        Lesson::MoveTogether,
        Lesson::Patrol,
        Lesson::SetStance,
        Lesson::StopUnits,
        Lesson::LayMine,
        Lesson::BoardCarrier,
        Lesson::LeaveCarrier,
        Lesson::CallSupport,
        Lesson::Promote,
        Lesson::QuickSave,
        Lesson::ControlsHelp,
    ];

    /// The name stored in the settings file; it must never change, or players are taught the lesson again.
    fn id(self) -> &'static str {
        match self {
            Lesson::PlaceStructure => "place_structure",
            Lesson::JumpToAlert => "jump_to_alert",
            Lesson::RepairStructure => "repair_structure",
            Lesson::ScrollMap => "scroll_map",
            Lesson::ZoomMap => "zoom_map",
            Lesson::TurnMap => "turn_map",
            Lesson::SelectUnits => "select_units",
            Lesson::MoveUnits => "move_units",
            Lesson::AttackMove => "attack_move",
            Lesson::BuildSomething => "build_something",
            Lesson::JumpHome => "jump_home",
            Lesson::SaveGroup => "save_group",
            Lesson::RecallGroup => "recall_group",
            Lesson::SetRally => "set_rally",
            Lesson::QueueOrders => "queue_orders",
            Lesson::MoveTogether => "move_together",
            Lesson::Patrol => "patrol",
            Lesson::SetStance => "set_stance",
            Lesson::StopUnits => "stop_units",
            Lesson::LayMine => "lay_mine",
            Lesson::BoardCarrier => "board_carrier",
            Lesson::LeaveCarrier => "leave_carrier",
            Lesson::CallSupport => "call_support",
            Lesson::Promote => "promote",
            Lesson::QuickSave => "quick_save",
            Lesson::ControlsHelp => "controls_help",
        }
    }

    fn instruction(self, keys: &KeyBindings) -> String {
        let key = |action| keys.label(action);
        match self {
            Lesson::PlaceStructure => tr(
                "A structure is ready: click its tile, then the ground near your base where it should stand.",
            )
            .to_string(),
            Lesson::JumpToAlert => tr_fmt(
                "You are under attack! Press {} to look at the spot.",
                &[&key(Action::JumpToAlert)],
            ),
            Lesson::RepairStructure => tr_fmt(
                "One of your structures is damaged: press {} and click it to repair it. {} sells one the same way.",
                &[&key(Action::RepairTool), &key(Action::SellTool)],
            ),
            Lesson::ScrollMap => tr_fmt(
                "Look around the map: {}{}{}{}, the arrow keys, or drag it with the middle mouse button.",
                &[
                    &key(Action::ScrollUp),
                    &key(Action::ScrollLeft),
                    &key(Action::ScrollDown),
                    &key(Action::ScrollRight),
                ],
            ),
            Lesson::ZoomMap => {
                tr("Zoom in and out with the mouse wheel, or pinch on a touchpad.").to_string()
            }
            Lesson::TurnMap => tr_fmt(
                "Turn the view with {} and {}; {} turns it back.",
                &[
                    &key(Action::RotateLeft),
                    &key(Action::RotateRight),
                    &key(Action::ResetRotation),
                ],
            ),
            Lesson::SelectUnits => tr(
                "Select units: click one or drag a box around several. A double-click selects every unit of that kind on screen.",
            )
            .to_string(),
            Lesson::MoveUnits => tr(
                "With units selected, right-click the ground to send them there. Right-click an enemy to attack it.",
            )
            .to_string(),
            Lesson::AttackMove => tr(
                "Ctrl + right-click sends the selected units to fight anything they meet on the way.",
            )
            .to_string(),
            Lesson::BuildSomething => tr(
                "Build something: click a tile in the panel on the right. A right-click on the tile cancels it and returns the credits.",
            )
            .to_string(),
            Lesson::JumpHome => tr_fmt(
                "Press {} to return to your base from anywhere.",
                &[&key(Action::JumpHome)],
            ),
            Lesson::SaveGroup => tr(
                "Select some units and press Ctrl+1 to save them as group 1. Groups go up to 9.",
            )
            .to_string(),
            Lesson::RecallGroup => tr(
                "Press the number of a saved group to select it. Pressed twice quickly, it also shows you where the group is.",
            )
            .to_string(),
            Lesson::SetRally => tr(
                "Select a structure that makes units and right-click the ground: new units will gather there.",
            )
            .to_string(),
            Lesson::QueueOrders => tr(
                "Hold Shift while right-clicking to give the selected units several goals one after another.",
            )
            .to_string(),
            Lesson::MoveTogether => tr(
                "Hold Alt (Option) while right-clicking: the group keeps to its slowest unit and arrives together.",
            )
            .to_string(),
            Lesson::Patrol => tr_fmt(
                "Hold {} and right-click: the selected units patrol between here and there.",
                &[&key(Action::Patrol)],
            ),
            Lesson::SetStance => tr_fmt(
                "Tell the selected units how to behave: {} aggressive, {} hold position, {} hold fire.",
                &[
                    &key(Action::StanceAggressive),
                    &key(Action::StanceHoldPosition),
                    &key(Action::StanceHoldFire),
                ],
            ),
            Lesson::StopUnits => tr_fmt(
                "Press {} to stop the selected units where they are.",
                &[&key(Action::Stop)],
            ),
            Lesson::LayMine => tr_fmt(
                "Select an engineer and press {} to bury a mine where it stands.",
                &[&key(Action::LayMine)],
            ),
            Lesson::BoardCarrier => tr(
                "Select infantry and right-click your Troop Carrier: they climb in.",
            )
            .to_string(),
            Lesson::LeaveCarrier => tr_fmt(
                "Select the Troop Carrier and press {} to let its passengers out.",
                &[&key(Action::Unload)],
            ),
            Lesson::CallSupport => tr_fmt(
                "Support is ready: press {} for a recon flight or, with a Tech Center, {} for an artillery barrage, then click the map.",
                &[&key(Action::ReconFlight), &key(Action::Barrage)],
            ),
            Lesson::Promote => tr_fmt(
                "A new age has come: select older units near the structure that makes them and press {} to promote them.",
                &[&key(Action::Promote)],
            ),
            Lesson::QuickSave => tr_fmt(
                "Press {} to save the game at any time and {} to load it again.",
                &[&key(Action::QuickSave), &key(Action::QuickLoad)],
            ),
            Lesson::ControlsHelp => tr_fmt(
                "Press {} to see every control on one page.",
                &[&key(Action::ControlsHelp)],
            ),
        }
    }

    /// Whether the player could follow the lesson right now.
    fn fits(self, situation: &Situation) -> bool {
        match self {
            Lesson::PlaceStructure => situation.structure_ready,
            Lesson::JumpToAlert => situation.attacked,
            Lesson::RepairStructure => situation.structure_damaged,
            Lesson::SelectUnits
            | Lesson::MoveUnits
            | Lesson::AttackMove
            | Lesson::SaveGroup
            | Lesson::QueueOrders
            | Lesson::Patrol
            | Lesson::SetStance
            | Lesson::StopUnits => situation.units > 0,
            Lesson::MoveTogether => situation.units > 1,
            Lesson::BuildSomething | Lesson::JumpHome => situation.has_base,
            Lesson::RecallGroup => situation.group_saved,
            Lesson::SetRally => situation.has_producer,
            Lesson::LayMine => situation.has_engineer,
            Lesson::BoardCarrier => situation.has_carrier && situation.has_infantry,
            Lesson::LeaveCarrier => situation.carrier_loaded,
            Lesson::CallSupport => situation.support_charged,
            Lesson::Promote => situation.age_turned,
            Lesson::QuickSave => situation.can_save,
            Lesson::ScrollMap | Lesson::ZoomMap | Lesson::TurnMap | Lesson::ControlsHelp => true,
        }
    }
}

/// What the player has and what is going on, as far as it decides which lesson fits.
#[derive(Default, Clone, Copy, Debug)]
pub struct Situation {
    units: usize,
    has_base: bool,
    has_producer: bool,
    has_engineer: bool,
    has_infantry: bool,
    has_carrier: bool,
    carrier_loaded: bool,
    group_saved: bool,
    structure_ready: bool,
    structure_damaged: bool,
    attacked: bool,
    support_charged: bool,
    age_turned: bool,
    can_save: bool,
}

fn next_lesson(situation: &Situation, learned: &[String]) -> Option<Lesson> {
    Lesson::ALL
        .into_iter()
        .find(|&lesson| !is_learned(lesson, learned) && lesson.fits(situation))
}

fn is_learned(lesson: Lesson, learned: &[String]) -> bool {
    learned.iter().any(|id| id == lesson.id())
}

fn learned_from(command: &PlayerCommand) -> Vec<Lesson> {
    match command {
        PlayerCommand::Ground {
            order,
            queued,
            together,
            ..
        } => {
            let by_order = match order {
                GroundOrder::Move => Lesson::MoveUnits,
                GroundOrder::AttackMove => Lesson::AttackMove,
                GroundOrder::Patrol => Lesson::Patrol,
            };
            [
                Some(by_order),
                queued.then_some(Lesson::QueueOrders),
                together.then_some(Lesson::MoveTogether),
            ]
            .into_iter()
            .flatten()
            .collect()
        }
        PlayerCommand::PlaceStructure { .. } | PlayerCommand::LayWall { .. } => {
            vec![Lesson::PlaceStructure]
        }
        PlayerCommand::OrderStructure {
            kind: StructureOrderKind::ToggleRepair,
            ..
        } => vec![Lesson::RepairStructure],
        PlayerCommand::SetRally { .. } => vec![Lesson::SetRally],
        PlayerCommand::SetStance { .. } => vec![Lesson::SetStance],
        PlayerCommand::Stop { .. } => vec![Lesson::StopUnits],
        PlayerCommand::LayMines { .. } => vec![Lesson::LayMine],
        PlayerCommand::Board { .. } => vec![Lesson::BoardCarrier],
        PlayerCommand::Unload { .. } => vec![Lesson::LeaveCarrier],
        PlayerCommand::CallSupport { .. } => vec![Lesson::CallSupport],
        PlayerCommand::Promote { .. } => vec![Lesson::Promote],
        _ => Vec::new(),
    }
}

/// How far the player has moved the camera by hand in this match.
#[derive(Default)]
struct CameraUse {
    last: Option<(Vec2, f32, f32)>,
    scrolled: f32,
    zoomed: f32,
    turned: f32,
}

impl CameraUse {
    fn follow(&mut self, camera: &RtsCamera) {
        let now = (camera.focus.xz(), camera.target_distance, camera.yaw());
        if let Some((focus, distance, yaw)) = self.last.replace(now) {
            let step = focus.distance(now.0);
            if step < LONGEST_SCROLL_STEP {
                self.scrolled += step;
            }
            self.zoomed += (now.1 - distance).abs();
            self.turned += (now.2 - yaw).abs();
        }
    }

    fn lessons(&self) -> impl Iterator<Item = Lesson> {
        [
            (self.scrolled > SCROLLED_ENOUGH, Lesson::ScrollMap),
            (self.zoomed > ZOOMED_ENOUGH, Lesson::ZoomMap),
            (self.turned > TURNED_ENOUGH, Lesson::TurnMap),
        ]
        .into_iter()
        .filter_map(|(done, lesson)| done.then_some(lesson))
    }
}

#[derive(Resource, Default)]
pub struct ControlsGuide {
    shown: Option<Lesson>,
    flash_secs: f32,
    camera_use: CameraUse,
}

#[derive(Component)]
pub struct GuidePanel;

#[derive(Component)]
pub struct GuideCounter;

#[derive(Component)]
pub struct GuideText;

/// Everything besides the orders given that shows which controls the player used.
#[derive(SystemParam)]
pub struct ControlsUsed<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    queue: Res<'w, CommandQueue>,
    production: Res<'w, Production>,
    alert: Res<'w, LastAlert>,
    groups: Res<'w, ControlGroups>,
    cameras: Query<'w, 's, &'static RtsCamera>,
    selected_units: Query<'w, 's, &'static Team, (With<Unit>, With<Selected>)>,
}

impl ControlsUsed<'_, '_> {
    fn lessons(&self, team: Team, bindings: &KeyBindings, can_save: bool) -> Vec<Lesson> {
        let pressed = |action| bindings.just_pressed(&self.keys, action);
        let looks_at_alert = self.alert.0.is_some_and(|spot| {
            self.cameras
                .iter()
                .any(|camera| camera.focus.xz().distance(spot.xz()) < 1.0)
        });
        let building = Lane::ALL
            .into_iter()
            .any(|lane| !self.production.lane(team, lane).is_idle());
        let by_state = [
            (looks_at_alert, Lesson::JumpToAlert),
            (
                pressed(Action::JumpHome) || self.keys.just_pressed(KeyCode::Home),
                Lesson::JumpHome,
            ),
            (pressed(Action::ControlsHelp), Lesson::ControlsHelp),
            (can_save && pressed(Action::QuickSave), Lesson::QuickSave),
            (building, Lesson::BuildSomething),
            (self.groups.any_saved(), Lesson::SaveGroup),
            (self.groups.any_recalled(), Lesson::RecallGroup),
            (
                self.selected_units.iter().any(|&owner| owner == team),
                Lesson::SelectUnits,
            ),
        ]
        .into_iter()
        .filter_map(|(done, lesson)| done.then_some(lesson));
        self.queue
            .waiting_of(team)
            .flat_map(learned_from)
            .chain(by_state)
            .collect()
    }
}

pub fn spawn_guide_panel(mut commands: Commands, fonts: Res<UiFonts>) {
    commands.insert_resource(ControlsGuide::default());
    commands
        .spawn((
            GuidePanel,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(12.0),
                top: Val::Px(BELOW_GROUP_BAR),
                width: Val::Px(PANEL_WIDTH),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(PANEL.with_alpha(0.92)),
            BorderColor::all(FRAME_BRIGHT),
            Visibility::Hidden,
        ))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    column_gap: Val::Px(16.0),
                    ..default()
                })
                .with_children(|header| {
                    header.spawn((
                        GuideCounter,
                        fonts.heading("", BODY, ACCENT),
                        Node {
                            flex_grow: 1.0,
                            ..default()
                        },
                    ));
                    header
                        .spawn(fonts.text(tr("skip  >"), FINE, TEXT_DIM))
                        .observe(skip_lesson);
                    header
                        .spawn(fonts.text(tr("turn off  ×"), FINE, TEXT_DIM))
                        .observe(|_: On<PointerClick>, mut settings: ResMut<GameSettings>| {
                            settings.controls_guide = false;
                        });
                });
            panel.spawn((GuideText, fonts.text("", BODY, TEXT_MAIN)));
        });
}

fn skip_lesson(
    _: On<PointerClick>,
    mut settings: ResMut<GameSettings>,
    mut guide: ResMut<ControlsGuide>,
) {
    if let Some(lesson) = guide.shown.take()
        && !is_learned(lesson, &settings.learned_controls)
    {
        settings.learned_controls.push(lesson.id().to_string());
    }
}

/// Runs between the player's input and the simulation, while the orders just given still wait in the queue.
pub fn notice_used_controls(
    used: ControlsUsed,
    view: LocalView,
    menu: Res<MenuState>,
    session: Option<Res<NetSession>>,
    mut settings: ResMut<GameSettings>,
    mut guide: ResMut<ControlsGuide>,
    mut cues: MessageWriter<SoundCue>,
    mut notifications: ResMut<Notifications>,
) {
    if !settings.controls_guide || menu.is_open() || view.is_spectating() {
        return;
    }
    if let Ok(camera) = used.cameras.single() {
        guide.camera_use.follow(camera);
    }
    let mut used_now = used.lessons(view.team(), &settings.keys, session.is_none());
    used_now.extend(guide.camera_use.lessons());
    for lesson in used_now {
        if is_learned(lesson, &settings.learned_controls) {
            continue;
        }
        settings.learned_controls.push(lesson.id().to_string());
        if guide.shown == Some(lesson) {
            guide.flash_secs = DONE_FLASH_SECS;
            cues.write(SoundCue::interface(Sound::UnitAcknowledge));
        }
    }
    let all_learned = Lesson::ALL
        .into_iter()
        .all(|lesson| is_learned(lesson, &settings.learned_controls));
    if all_learned {
        settings.controls_guide = false;
        notifications.push(tr(
            "You know all the controls: the guide has turned itself off",
        ));
    }
}

/// The parts of the battle a lesson may depend on.
#[derive(SystemParam)]
pub struct Surroundings<'w, 's> {
    production: Res<'w, Production>,
    alert: Res<'w, LastAlert>,
    groups: Res<'w, ControlGroups>,
    support: Res<'w, SupportPowers>,
    age: Res<'w, AgeTurned>,
    session: Option<Res<'w, NetSession>>,
    units: Query<'w, 's, (&'static Unit, &'static Team, Option<&'static Passengers>)>,
    buildings: Query<'w, 's, (&'static Building, &'static Team, &'static Health)>,
}

impl Surroundings<'_, '_> {
    fn situation(&self, team: Team) -> Situation {
        let mut situation = Situation {
            group_saved: self.groups.any_saved(),
            structure_ready: Lane::ALL
                .into_iter()
                .any(|lane| self.production.lane(team, lane).ready.is_some()),
            attacked: self.alert.0.is_some(),
            age_turned: self.age.0.is_some(),
            can_save: self.session.is_none(),
            ..default()
        };
        for (unit, _, passengers) in self.units.iter().filter(|(_, owner, _)| **owner == team) {
            let kind = unit.0;
            if kind.is_harvester() {
                continue;
            }
            situation.units += 1;
            situation.has_engineer |= kind.is_engineer();
            situation.has_infantry |= kind.spec().armor == ArmorClass::Infantry;
            situation.has_carrier |= kind.carries_troops();
            situation.carrier_loaded |= passengers.is_some_and(|aboard| !aboard.0.is_empty());
        }
        for (building, _, health) in self
            .buildings
            .iter()
            .filter(|(_, owner, _)| **owner == team)
        {
            situation.has_base = true;
            situation.has_producer |= produces_units(building.kind);
            situation.structure_damaged |= health.current < health.max;
            situation.support_charged |= [SupportPower::ReconSweep, SupportPower::Barrage]
                .into_iter()
                .any(|power| {
                    power.requires() == building.kind && self.support.is_charged(team, power)
                });
        }
        situation
    }
}

/// Shows one lesson at a time, giving way to the tutorial and to field tips, which use the same corner.
pub fn show_controls_guide(
    time: Res<Time<Real>>,
    view: LocalView,
    settings: Res<GameSettings>,
    surroundings: Surroundings,
    tutorial: Option<Res<Tutorial>>,
    tips: Query<&Visibility, (With<TipPanel>, Without<GuidePanel>)>,
    mut guide: ResMut<ControlsGuide>,
    mut panels: Query<(&mut Visibility, &mut BorderColor), With<GuidePanel>>,
    mut counters: Query<&mut Text, (With<GuideCounter>, Without<GuideText>)>,
    mut texts: Query<(&mut Text, &mut TextColor), (With<GuideText>, Without<GuideCounter>)>,
) {
    let Ok((mut visibility, mut border)) = panels.single_mut() else {
        return;
    };
    let corner_taken = tutorial.is_some_and(|tutorial| tutorial.is_showing())
        || tips.iter().any(|tip| *tip != Visibility::Hidden);
    let shown_before = guide.shown;
    if !settings.controls_guide || corner_taken || view.is_spectating() {
        guide.shown = None;
        guide.flash_secs = 0.0;
    } else if guide.flash_secs > 0.0 {
        guide.flash_secs -= time.delta_secs();
    } else {
        let situation = surroundings.situation(view.team());
        guide.shown = next_lesson(&situation, &settings.learned_controls);
    }
    let Some(lesson) = guide.shown else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let just_learned = guide.flash_secs > 0.0;
    let (edge, color) = if just_learned {
        (GOOD, GOOD)
    } else {
        (FRAME_BRIGHT, TEXT_MAIN)
    };
    border.set_if_neq(BorderColor::all(edge));
    for (_, mut text_color) in &mut texts {
        text_color.set_if_neq(TextColor(color));
    }
    if shown_before == guide.shown && !settings.is_changed() {
        return;
    }
    let learned = Lesson::ALL
        .into_iter()
        .filter(|&lesson| is_learned(lesson, &settings.learned_controls))
        .count();
    for mut counter in &mut counters {
        counter.set_if_neq(Text(tr_fmt(
            "CONTROLS GUIDE  {} / {}",
            &[&learned, &Lesson::ALL.len()],
        )));
    }
    for (mut text, _) in &mut texts {
        text.set_if_neq(Text(lesson.instruction(&settings.keys)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(lessons: &[Lesson]) -> Vec<String> {
        lessons.iter().map(|lesson| lesson.id().into()).collect()
    }

    #[test]
    fn lessons_come_in_order_and_skip_what_the_player_knows() {
        let start = Situation {
            units: 3,
            has_base: true,
            ..default()
        };
        assert_eq!(next_lesson(&start, &[]), Some(Lesson::ScrollMap));
        let camera_known = ids(&[Lesson::ScrollMap, Lesson::ZoomMap, Lesson::TurnMap]);
        assert_eq!(
            next_lesson(&start, &camera_known),
            Some(Lesson::SelectUnits)
        );
    }

    #[test]
    fn what_needs_doing_now_goes_ahead_and_what_cannot_be_done_waits() {
        let ready = Situation {
            structure_ready: true,
            ..default()
        };
        assert_eq!(next_lesson(&ready, &[]), Some(Lesson::PlaceStructure));
        let everything_but_mines: Vec<Lesson> = Lesson::ALL
            .into_iter()
            .filter(|&lesson| lesson != Lesson::LayMine)
            .collect();
        let learned = ids(&everything_but_mines);
        assert_eq!(next_lesson(&Situation::default(), &learned), None);
        let engineer = Situation {
            has_engineer: true,
            ..default()
        };
        assert_eq!(next_lesson(&engineer, &learned), Some(Lesson::LayMine));
    }

    #[test]
    fn one_order_can_teach_several_controls() {
        let order = PlayerCommand::Ground {
            units: Vec::new(),
            goal: IVec2::ZERO,
            order: GroundOrder::AttackMove,
            queued: true,
            refinery: None,
            together: false,
        };
        assert_eq!(
            learned_from(&order),
            [Lesson::AttackMove, Lesson::QueueOrders]
        );
    }

    #[test]
    fn stored_names_are_distinct() {
        let mut names = ids(&Lesson::ALL);
        names.sort();
        names.dedup();
        assert_eq!(names.len(), Lesson::ALL.len());
    }
}
