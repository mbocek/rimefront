use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::network::{Arrival, Link, Message};
use crate::world_store::{HostingRecord, SaveReport, SavedWorld, WorldStore, restore};
use crate::world_view::{Effect, MinedCrystal, SentView, WorldEffects, WorldNews, WorldSnapshot};
use rimefront_sim::levels::{ActiveLevel, Difficulty, LevelDefinition, Objective};
use rimefront_sim::match_flow::{GameState, HostedWorld, RestoringSave, deploy_newcomer};
use rimefront_sim::sim::alliances::AllianceOffers;
use rimefront_sim::sim::catalog::{Alliance, Diplomacy, SIDE_PALETTE, SideColor, Team};
use rimefront_sim::sim::determinism::run_schedules_on_one_thread;
use rimefront_sim::sim::eras::{AgeSchedule, Era};
use rimefront_sim::sim::neutral_sites::{footprint_is_free, spawn_unclaimed_site};
use rimefront_sim::sim::notifications::AwayLosses;
use rimefront_sim::sim::player_commands::{CommandQueue, PlayerCommand, SimulationTick};
use rimefront_sim::sim::production::UnitLimit;
use rimefront_sim::sim::sides::{Shelter, retire_side, side_stands};
use rimefront_sim::world::map::{GameMap, base_sites, map_bounds};
use rimefront_sim::world::sites::{free_starting_site, neutral_site_in_square, squares_within};
use rimefront_sim::world::terrain::Landscape;
use rimefront_sim::{SIMULATION_TICK, SimulationPlugin};

mod absence;
mod alliances;
mod computer_sides;
mod deposits;
mod finale;
mod promotion;
#[cfg(test)]
mod tests;

pub use absence::AbsenceRules;
use promotion::settle_the_age;

/// A connection to one player of a world: a network link, or a channel when the game runs the world itself.
pub trait WorldConnection: Send {
    /// False once the connection has gone.
    fn send(&self, message: &Message) -> bool;
    fn drain(&mut self) -> Vec<Arrival>;
}

impl WorldConnection for Link {
    fn send(&self, message: &Message) -> bool {
        Link::send(self, message)
    }

    fn drain(&mut self) -> Vec<Arrival> {
        Link::drain(self)
    }
}

/// One end of a connection within this machine, for a world the game runs on a thread of its own.
pub struct LocalConnection {
    outbox: Sender<Message>,
    inbox: Receiver<Message>,
}

/// Two ends of a connection within this machine: one for the player, one for the world.
pub fn local_connection() -> (LocalConnection, LocalConnection) {
    let (to_world, from_player) = channel();
    let (to_player, from_world) = channel();
    (
        LocalConnection {
            outbox: to_world,
            inbox: from_world,
        },
        LocalConnection {
            outbox: to_player,
            inbox: from_player,
        },
    )
}

impl WorldConnection for LocalConnection {
    fn send(&self, message: &Message) -> bool {
        self.outbox.send(message.clone()).is_ok()
    }

    fn drain(&mut self) -> Vec<Arrival> {
        let mut arrivals: Vec<Arrival> = self.inbox.try_iter().map(Arrival::Message).collect();
        if matches!(
            self.inbox.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Disconnected)
        ) {
            arrivals.push(Arrival::ConnectionLost);
        }
        arrivals
    }
}

/// The secret a player comes back to a world with, to command their side again; their game keeps it.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct PlayerKey(String);

impl PlayerKey {
    pub fn new_random() -> Self {
        let mut bytes = [0u8; 16];
        SystemRandom::new()
            .fill(&mut bytes)
            .expect("the system has randomness");
        Self(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }

    pub fn from_saved(text: &str) -> Option<Self> {
        let text = text.trim();
        let well_formed = text.len() == 32 && text.chars().all(|c| c.is_ascii_hexdigit());
        well_formed.then(|| Self(text.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The version of what a world and its players say to each other after the game enters it: the messages and
/// everything they carry, the kinds of units, structures, sounds and news included. A world lets in only a
/// game of the same protocol, whatever either's version, since the game only mirrors the world's battle.
/// `fixtures/world_protocol.txt` changes with it; see docs/compatibility.md.
pub const WORLD_PROTOCOL: u32 = 11;

/// Why a game speaking `protocol` cannot enter this world; `None` when it can.
fn protocol_refusal(protocol: u32) -> Option<&'static str> {
    match protocol.cmp(&WORLD_PROTOCOL) {
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Less => {
            Some("The world is newer than this game: update the game to enter it")
        }
        std::cmp::Ordering::Greater => {
            Some("The world is older than this game: its server needs updating")
        }
    }
}

/// Two sides' colours closer than this, as `SideColor::distance` measures, are too alike to tell apart.
const ALIKE_COLORS: u32 = 3 * 45 * 45;

/// `wanted` when it is apart enough from every colour `taken`; otherwise the colour of the palette furthest
/// from all of them.
fn distinct_color(wanted: Option<SideColor>, taken: impl Iterator<Item = SideColor>) -> SideColor {
    let taken: Vec<SideColor> = taken.collect();
    let nearest = |color: SideColor| {
        taken
            .iter()
            .map(|&other| color.distance(other))
            .min()
            .unwrap_or(u32::MAX)
    };
    if let Some(wanted) = wanted.filter(|&wanted| nearest(wanted) >= ALIKE_COLORS) {
        return wanted;
    }
    SIDE_PALETTE
        .iter()
        .map(|&(_, color)| color)
        .max_by_key(|&color| nearest(color))
        .unwrap_or(SIDE_PALETTE[0].1)
}

/// Players are sent a view every this many ticks: ten a second, half the headers and steps of one a tick,
/// and the game glides its units between them.
pub const TICKS_PER_VIEW: u64 = 2;
const TICKS_BETWEEN_LOOKS_AT_COMPUTER_SIDES: u64 = 20;

/// Without it computer sides, paid an income, build without end: 278 units became 1646 in four hours of a
/// soak with twenty players (`rimefront-world-soak`).
const MOST_UNITS_PER_SIDE: usize = 120;

/// How often a world may grow a new crystal deposit.
const TICKS_BETWEEN_DEPOSITS: u64 = 10 * 60 * 20;

/// How often a player present without a computer side near is given one: rarely enough that beating one
/// leaves the player some peace first.
const TICKS_BETWEEN_COMPUTER_NEIGHBOURS: u64 = 5 * 60 * 20;

/// The longest nickname a world keeps, in characters; the game's field takes no more either.
pub const LONGEST_NICKNAME: usize = 16;

/// A nickname as a world keeps it: control characters dropped, trimmed, at most `LONGEST_NICKNAME`
/// characters; `None` when nothing is left. It is a name in a game, not an account, and is checked by nobody.
pub fn kept_nickname(typed: &str) -> Option<String> {
    let cleaned: String = typed
        .chars()
        .filter(|&character| !character.is_control() && !reorders_or_hides(character))
        .collect();
    let kept: String = cleaned.trim().chars().take(LONGEST_NICKNAME).collect();
    let kept = kept.trim_end().to_string();
    (!kept.is_empty()).then_some(kept)
}

/// Zero-width and direction-changing characters, which could hide or reorder a name in the hall of fame.
fn reorders_or_hides(character: char) -> bool {
    matches!(
        character,
        '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}'
    )
}

fn looks_at_projects(tick: u64) -> u64 {
    tick / TICKS_BETWEEN_LOOKS_AT_COMPUTER_SIDES
}

fn ticks_in(duration: Duration) -> u64 {
    (duration.as_secs_f64() / SIMULATION_TICK.as_secs_f64()).round() as u64
}

struct WorldPlayer {
    connection: Box<dyn WorldConnection>,
    /// None until the player has entered.
    team: Option<Team>,
    /// When the player entered, counted in entries to the world, so the latest of two on one side stays.
    entry: u64,
    sent: SentView,
}

/// A persistent world: the simulation of a wilds world run without drawing anything, its players' orders
/// taken from their connections. The dedicated server runs one, and the game runs one on a thread of its own
/// for a world played alone. Map queries are per thread, so a world lives on the thread that made it.
pub struct WorldHost {
    app: App,
    players: Vec<WorldPlayer>,
    level_side_taken: bool,
    sides_of_players: HashMap<PlayerKey, Team>,
    entries: u64,
    absence: AbsenceRules,
    /// The tick each side of a player who is not connected was left at.
    away_since: HashMap<Team, u64>,
    /// What each away side had lost when its player left; not saved, so a restarted world has none.
    losses_when_left: HashMap<Team, AwayLosses>,
    /// Sides that arrived late in the age, promoted for free when it turns.
    late_in_the_age: BTreeSet<Team>,
    /// What the player of each side is called, as they last entered.
    nicknames: BTreeMap<Team, String>,
    /// How many sides joined each camp, by its lowest side, through offers let through this step.
    joining_this_step: BTreeMap<Team, usize>,
    /// The tick each side's Project has stood since.
    projects_standing_since: BTreeMap<Team, u64>,
    /// The longest any Project of each side stood, in ticks, counting the one standing only once it falls.
    projects_held_longest: BTreeMap<Team, u64>,
    /// What the world promoted of each away side when the age turned, to tell its player on return; not saved.
    promoted_while_away: HashMap<Team, (u32, u32)>,
    /// The generated site each newcomer's side was deployed on.
    sites: HashMap<Team, IVec2>,
    /// The computer sides that keep the world from standing empty, and the sites they hold.
    computer_sides: HashMap<Team, IVec2>,
    /// Every side's colour, apart enough from the others' to tell them by.
    colors: HashMap<Team, SideColor>,
    /// The middles of the crystal deposits the world grew since it began.
    deposits: Vec<IVec2>,
    effects: WorldEffects,
    mined: MinedCrystal,
    /// Effects since the last views went out.
    unshown_effects: Vec<Effect>,
    store: Option<KeptStore>,
}

/// Where a world is saved, how often, and when it last was.
struct KeptStore {
    store: WorldStore,
    every: Duration,
    every_ticks: u64,
    last_saved_tick: u64,
}

impl WorldHost {
    pub fn new(map_seed: u64) -> Self {
        Self::with_ages(map_seed, None)
    }

    /// A new world whose ages turn on `ages`; without one it stays in the modern age.
    pub fn with_ages(map_seed: u64, ages: Option<AgeSchedule>) -> Self {
        let mut host = Self::hosting(Self::started(map_seed, ages, false));
        host.place_neutral_sites(squares_within(map_bounds()));
        host
    }

    /// Puts the neutral site of each square down on the first of its spots with free ground.
    fn place_neutral_sites(&mut self, squares: Vec<IVec2>) {
        let world = self.app.world_mut();
        let map_seed = world.resource::<ActiveLevel>().0.map_seed;
        world.resource_scope(|world, mut map: Mut<GameMap>| {
            let mut commands = world.commands();
            for square in squares {
                let (kind, spots) = neutral_site_in_square(map_seed, square);
                if let Some(origin) = spots
                    .into_iter()
                    .find(|&origin| footprint_is_free(&map, kind, origin))
                {
                    spawn_unclaimed_site(&mut commands, &mut map, kind, origin);
                }
            }
        });
        world.flush();
    }

    /// A new side on the free site nearest `near`; the neutral sites of any ground the world widened by
    /// for it go down with it.
    fn deploy_side_near(&mut self, near: IVec2) -> Option<(Team, IVec2)> {
        let before = map_bounds();
        let deployed = deploy_newcomer(self.app.world_mut(), near)?;
        let after = map_bounds();
        if after != before {
            let old = squares_within(before);
            let new = squares_within(after)
                .into_iter()
                .filter(|square| !old.contains(square))
                .collect();
            self.place_neutral_sites(new);
        }
        Some(deployed)
    }

    /// The world as it was saved, with its players' sides kept for them; nobody is connected yet.
    pub fn resume(saved: &SavedWorld) -> Self {
        let mut app = Self::started(saved.map_seed(), saved.ages(), true);
        let world = app.world_mut();
        let mined = restore(world, saved);
        world.remove_resource::<RestoringSave>();
        world.resource_mut::<SimulationTick>().0 = saved.tick();
        settle_the_age(world, saved.age_turned());
        let hosting = saved.hosting();
        world.resource_mut::<Shelter>().0 = hosting.sheltered.iter().copied().collect();
        let mut host = Self::hosting(app);
        host.mined = MinedCrystal::of_cells(mined);
        host.level_side_taken = hosting.level_side_taken;
        host.sides_of_players = hosting.players.iter().cloned().collect();
        host.sites = hosting.sites.iter().copied().collect();
        host.away_since = hosting.away_since.iter().copied().collect();
        host.computer_sides = hosting.computer_sides.iter().copied().collect();
        host.colors = hosting.colors.iter().copied().collect();
        host.deposits.clone_from(&hosting.deposits);
        host.late_in_the_age = hosting.late_in_the_age.iter().copied().collect();
        host.nicknames = hosting.nicknames.iter().cloned().collect();
        host.projects_standing_since = hosting.projects_standing_since.iter().copied().collect();
        host.projects_held_longest = hosting.projects_held_longest.iter().copied().collect();
        let world = host.app.world_mut();
        let mut diplomacy = world.resource_mut::<Diplomacy>();
        for camp in &hosting.alliances {
            for &member in camp.iter().skip(1) {
                diplomacy.join_camp_of(member, camp[0]);
            }
        }
        world.insert_resource(AllianceOffers::of(&hosting.alliance_offers));
        for &team in host.sides_of_players.values() {
            host.away_since.entry(team).or_insert(saved.tick());
        }
        host
    }

    /// Saves the world into `store` every `every` of world time, and once at once.
    pub fn keep_in(&mut self, store: WorldStore, every: Duration) -> io::Result<SaveReport> {
        self.store = Some(KeptStore {
            store,
            every,
            every_ticks: ticks_in(every).max(1),
            last_saved_tick: self.tick(),
        });
        self.save()
    }

    pub fn is_kept(&self) -> bool {
        self.store.is_some()
    }

    pub fn save(&mut self) -> io::Result<SaveReport> {
        let tick = self.tick();
        let hosting = self.hosting_record();
        let Some(kept) = &mut self.store else {
            return Ok(SaveReport::default());
        };
        kept.last_saved_tick = tick;
        kept.store.save(self.app.world_mut(), tick, hosting)
    }

    /// Saves the world on a thread of its own, so it goes on meanwhile; what the save before wrote.
    pub fn save_in_background(&mut self) -> io::Result<SaveReport> {
        let tick = self.tick();
        let hosting = self.hosting_record();
        let Some(kept) = &mut self.store else {
            return Ok(SaveReport::default());
        };
        kept.last_saved_tick = tick;
        kept.store
            .save_in_background(self.app.world_mut(), tick, hosting)
    }

    fn save_when_due(&mut self) {
        let due = self
            .store
            .as_ref()
            .is_some_and(|kept| self.tick() - kept.last_saved_tick >= kept.every_ticks);
        if !due {
            return;
        }
        if let Err(error) = self.save_in_background() {
            warn!("could not save the world: {error}");
        }
    }

    fn hosting_record(&self) -> HostingRecord {
        let shelter = self.app.world().resource::<Shelter>();
        let mut players: Vec<(PlayerKey, Team)> = self
            .sides_of_players
            .iter()
            .map(|(key, &team)| (key.clone(), team))
            .collect();
        players.sort_by_key(|(_, team)| *team);
        let mut sites: Vec<(Team, IVec2)> = self.sites.iter().map(|(&t, &s)| (t, s)).collect();
        sites.sort_by_key(|(team, _)| *team);
        let mut away_since: Vec<(Team, u64)> =
            self.away_since.iter().map(|(&t, &s)| (t, s)).collect();
        away_since.sort_by_key(|(team, _)| *team);
        let mut computer_sides: Vec<(Team, IVec2)> =
            self.computer_sides.iter().map(|(&t, &s)| (t, s)).collect();
        computer_sides.sort_by_key(|(team, _)| *team);
        let mut colors: Vec<(Team, SideColor)> =
            self.colors.iter().map(|(&t, &c)| (t, c)).collect();
        colors.sort_by_key(|(team, _)| *team);
        let world = self.app.world();
        HostingRecord {
            alliances: world.resource::<Diplomacy>().alliances(),
            alliance_offers: world.resource::<AllianceOffers>().pairs(),
            deposits: self.deposits.clone(),
            late_in_the_age: self.late_in_the_age.iter().copied().collect(),
            nicknames: self
                .nicknames
                .iter()
                .map(|(&team, name)| (team, name.clone()))
                .collect(),
            projects_standing_since: self.projects_standing_since.clone().into_iter().collect(),
            projects_held_longest: self.projects_held_longest.clone().into_iter().collect(),
            colors,
            computer_sides,
            level_side_taken: self.level_side_taken,
            sheltered: players
                .iter()
                .map(|(_, team)| *team)
                .filter(|&team| shelter.covers(team))
                .collect(),
            players,
            sites,
            away_since,
        }
    }

    /// The simulation of a world grown from `map_seed`, started; without the level's forces when a save
    /// is to take their place.
    fn started(map_seed: u64, ages: Option<AgeSchedule>, restoring: bool) -> App {
        let level = world_level(map_seed, ages);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO))
            .insert_resource(ActiveLevel(level))
            .insert_resource(HostedWorld)
            .insert_resource(UnitLimit(MOST_UNITS_PER_SIDE))
            .add_plugins(SimulationPlugin::default());
        if restoring {
            app.insert_resource(RestoringSave);
        }
        run_schedules_on_one_thread(&mut app);
        let startup_frame_limit = 10;
        for _ in 0..startup_frame_limit {
            let state = *app.world().resource::<State<GameState>>().get();
            if state == GameState::Playing && app.world().contains_resource::<GameMap>() {
                break;
            }
            app.world_mut()
                .resource_mut::<NextState<GameState>>()
                .set(GameState::Playing);
            app.update();
        }
        assert!(
            app.world().contains_resource::<GameMap>(),
            "the world never started"
        );
        app
    }

    fn hosting(app: App) -> Self {
        let level = &app.world().resource::<ActiveLevel>().0;
        let computer_sides: HashMap<Team, IVec2> = level
            .opponents()
            .map(|(team, enemy)| (team, enemy.force.site.origin()))
            .collect();
        let mut colors = HashMap::new();
        let mut computers: Vec<Team> = computer_sides.keys().copied().collect();
        computers.sort();
        for team in computers {
            let color = distinct_color(None, colors.values().copied());
            colors.insert(team, color);
        }
        Self {
            computer_sides,
            colors,
            deposits: Vec::new(),
            app,
            players: Vec::new(),
            level_side_taken: false,
            sides_of_players: HashMap::new(),
            entries: 0,
            absence: AbsenceRules::default(),
            away_since: HashMap::new(),
            losses_when_left: HashMap::new(),
            late_in_the_age: BTreeSet::new(),
            nicknames: BTreeMap::new(),
            joining_this_step: BTreeMap::new(),
            projects_standing_since: BTreeMap::new(),
            projects_held_longest: BTreeMap::new(),
            promoted_while_away: HashMap::new(),
            sites: HashMap::new(),
            effects: WorldEffects::default(),
            mined: MinedCrystal::default(),
            unshown_effects: Vec::new(),
            store: None,
        }
    }

    pub fn world(&mut self) -> &mut World {
        self.app.world_mut()
    }

    pub fn tick(&self) -> u64 {
        self.app.world().resource::<SimulationTick>().0
    }

    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    pub fn connect(&mut self, connection: Box<dyn WorldConnection>) {
        self.players.push(WorldPlayer {
            connection,
            team: None,
            entry: 0,
            sent: SentView::default(),
        });
    }

    pub fn set_absence_rules(&mut self, rules: AbsenceRules) {
        self.absence = rules;
    }

    /// Takes in what the players sent, lets `elapsed` of time pass in the world, then shows every player
    /// what changed in their view if a tick went by.
    pub fn step(&mut self, elapsed: Duration) {
        self.joining_this_step.clear();
        self.receive();
        self.shelter_sides_of_absent_players();
        let before = self.tick();
        let era_before = self.era();
        self.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(elapsed));
        self.app.update();
        if self.era() != era_before {
            self.promote_sides_the_age_left_behind();
        }
        if looks_at_projects(self.tick()) != looks_at_projects(before)
            && let Some(entry) = self.finale_decided()
        {
            self.end_the_world(entry);
            return;
        }
        let ticks_gone_by = self.tick() - before;
        self.wear_down_long_absent_sides(ticks_gone_by);
        let looks = |tick: u64| tick / TICKS_BETWEEN_LOOKS_AT_COMPUTER_SIDES;
        if looks(self.tick()) != looks(before) {
            self.retire_fallen_computer_sides();
        }
        let deposit_rounds = |tick: u64| tick / TICKS_BETWEEN_DEPOSITS;
        if deposit_rounds(self.tick()) != deposit_rounds(before) {
            self.grow_deposits(deposit_rounds(self.tick()));
        }
        let neighbour_rounds = |tick: u64| tick / TICKS_BETWEEN_COMPUTER_NEIGHBOURS;
        if neighbour_rounds(self.tick()) != neighbour_rounds(before) {
            self.bring_computer_sides_to_players();
        }
        let effects = self.effects.gather(self.app.world_mut());
        self.unshown_effects.extend(effects);
        self.mined.note(self.app.world_mut());
        if self.tick() / TICKS_PER_VIEW != before / TICKS_PER_VIEW {
            self.show_views();
        }
        self.save_when_due();
    }

    fn show_views(&mut self) {
        let effects = std::mem::take(&mut self.unshown_effects);
        let mut players: Vec<Team> = self.sides_of_players.values().copied().collect();
        players.sort();
        let news = WorldNews {
            tick: self.tick(),
            effects: &effects,
            mined: &self.mined,
            colors: &self.colors,
            players: &players,
        };
        let snapshot = WorldSnapshot::of(self.app.world_mut());
        let world = self.app.world();
        let mut kept_up = Vec::with_capacity(self.players.len());
        for player in &mut self.players {
            let Some(team) = player.team else {
                kept_up.push(true);
                continue;
            };
            let sent = match player.sent.next(world, &snapshot, team, &news) {
                Some(change) => player
                    .connection
                    .send(&Message::WorldView(Box::new(change))),
                None => true,
            };
            kept_up.push(sent);
        }
        let mut kept_up = kept_up.into_iter();
        self.players.retain(|_| kept_up.next().unwrap_or(true));
    }

    fn receive(&mut self) {
        let mut players = std::mem::take(&mut self.players);
        players.retain_mut(|player| {
            let mut connected = true;
            for arrival in player.connection.drain() {
                match arrival {
                    Arrival::Message(message) => self.answer(player, message),
                    Arrival::ConnectionLost => connected = false,
                }
            }
            connected
        });
        self.players = players;
        self.let_go_of_displaced_players();
    }

    /// A player's side with nothing left: its player is forgotten, its site freed and its number given out
    /// again.
    fn retire(&mut self, team: Team) {
        self.sides_of_players.retain(|_, &mut side| side != team);
        self.away_since.remove(&team);
        self.losses_when_left.remove(&team);
        self.late_in_the_age.remove(&team);
        self.nicknames.remove(&team);
        self.projects_standing_since.remove(&team);
        self.projects_held_longest.remove(&team);
        self.promoted_while_away.remove(&team);
        self.colors.remove(&team);
        if let Some(site) = self.sites.remove(&team) {
            free_starting_site(self.app.world_mut(), site);
        }
        retire_side(self.app.world_mut(), team);
    }

    /// A player who entered again elsewhere commands their side from there; the older connection goes.
    fn let_go_of_displaced_players(&mut self) {
        let mut latest: HashMap<Team, u64> = HashMap::new();
        for player in &self.players {
            if let Some(team) = player.team {
                let entry = latest.entry(team).or_default();
                *entry = (*entry).max(player.entry);
            }
        }
        self.players.retain(|player| {
            let displaced = player
                .team
                .is_some_and(|team| latest[&team] != player.entry);
            if displaced {
                player.connection.send(&Message::Refused {
                    reason: "You entered this world elsewhere".into(),
                });
            }
            !displaced
        });
    }

    fn answer(&mut self, player: &mut WorldPlayer, message: Message) {
        match (message, player.team) {
            (
                Message::EnterWorld {
                    protocol,
                    player: key,
                    color,
                    nickname,
                    ..
                },
                None,
            ) => {
                if let Some(reason) = protocol_refusal(protocol) {
                    player.connection.send(&Message::Refused {
                        reason: reason.into(),
                    });
                    return;
                }
                let Some(team) = self.side_for(&key) else {
                    player.connection.send(&Message::Refused {
                        reason: "The world has no room for you".into(),
                    });
                    return;
                };
                self.entries += 1;
                player.entry = self.entries;
                player.team = Some(team);
                self.paint(team, color);
                match nickname.as_deref().and_then(kept_nickname) {
                    Some(name) => self.nicknames.insert(team, name),
                    None => self.nicknames.remove(&team),
                };
                let level = &self.app.world().resource::<ActiveLevel>().0;
                player.connection.send(&Message::Entered {
                    team,
                    tick: self.tick(),
                    map_seed: level.map_seed,
                    ages: level.ages,
                });
            }
            (Message::Orders { commands }, Some(team)) => {
                let allowed: Vec<PlayerCommand> = commands
                    .into_iter()
                    .filter(|command| self.alliance_allowed(team, command))
                    .collect();
                let world = self.app.world_mut();
                let now = *world.resource::<SimulationTick>();
                let mut queue = world.resource_mut::<CommandQueue>();
                for command in allowed {
                    queue.issue(now, team, command);
                }
            }
            _ => {}
        }
    }

    /// Gives `team` the colour wanted for it, or the one furthest from the other sides' when that is too
    /// close to one of theirs or none was wanted.
    fn paint(&mut self, team: Team, wanted: Option<SideColor>) {
        let others: Vec<SideColor> = self
            .colors
            .iter()
            .filter(|&(&other, _)| other != team)
            .map(|(_, &color)| color)
            .collect();
        let kept = self.colors.get(&team).copied().filter(|_| wanted.is_none());
        let color = kept.unwrap_or_else(|| distinct_color(wanted, others.into_iter()));
        self.colors.insert(team, color);
    }

    /// A returning player's side if anything of it still stands, otherwise a new one.
    fn side_for(&mut self, key: &PlayerKey) -> Option<Team> {
        if let Some(&team) = self.sides_of_players.get(key) {
            if side_stands(self.app.world_mut(), team) {
                return Some(team);
            }
            self.retire(team);
        }
        let team = self.side_for_newcomer()?;
        self.sides_of_players.insert(key.clone(), team);
        Some(team)
    }

    /// The first player takes the level's own side; everyone after a generated site of their own.
    fn side_for_newcomer(&mut self) -> Option<Team> {
        let team = self.deploy_newcomer()?;
        if self.late_in_the_age() {
            self.late_in_the_age.insert(team);
        }
        Some(team)
    }

    fn deploy_newcomer(&mut self) -> Option<Team> {
        if !self.level_side_taken {
            self.level_side_taken = true;
            return Some(Team::Azure);
        }
        let first_base = base_sites()[0];
        let (team, site) = self.deploy_side_near(first_base)?;
        self.sites.insert(team, site);
        self.give_a_computer_neighbour(site, Difficulty::Normal);
        Some(team)
    }

    fn era(&self) -> Era {
        self.app.world().resource::<ActiveLevel>().0.era
    }
}

/// The level a world grows from: a wilds landscape around the usual four bases, in its first age.
pub fn world_level(map_seed: u64, ages: Option<AgeSchedule>) -> LevelDefinition {
    LevelDefinition {
        name: "World".into(),
        map_seed,
        landscape: Landscape::Wilds,
        objective: Objective::World,
        alliance: Alliance::FreeForAll,
        era: ages.map_or(Era::Modern, |ages| ages.age),
        ages,
        ..LevelDefinition::default()
    }
}
