use bevy::ecs::system::SystemState;

use super::computer_sides::{COMPUTER_NEIGHBOUR_REACH, STRUCTURES_FOR_A_HARD_NEIGHBOUR};
use super::finale::PROJECT_HELD_TO_WIN;
use super::*;
use crate::hall_of_fame;
use crate::world_view::{Thing, WorldMirror, things_in_view};
use rimefront_sim::SIMULATION_TICK;
use rimefront_sim::sim::ai::AiCommanders;
use rimefront_sim::sim::catalog::{BuildingKind, ShotLook, UnitKind};
use rimefront_sim::sim::components::{Building, HarvestState, Harvester, Health, Unit};
use rimefront_sim::sim::determinism::SimId;
use rimefront_sim::sim::economy::Economies;
use rimefront_sim::sim::intel::Intel;
use rimefront_sim::sim::neutral_sites::UnclaimedSite;
use rimefront_sim::sim::notifications::SideNews;
use rimefront_sim::sim::player_commands::{GroundOrder, PlayerCommand};
use rimefront_sim::sim::production::{
    BuildItem, EnqueueRefusal, Lane, Production, placement_context,
};
use rimefront_sim::sim::promotion::AgeTurned;
use rimefront_sim::sim::spawn::{spawn_building, spawn_unit};
use rimefront_sim::world::map::{GameMap, cell_center, chunk_of, world_to_cell};
use rimefront_sim::world::sites::StartingSites;

fn follow(mirror: &mut WorldMirror, player: &mut LocalConnection) -> usize {
    let mut bytes = 0;
    for arrival in player.drain() {
        if let Arrival::Message(message @ Message::WorldView(_)) = arrival {
            bytes += crate::link::encode(&message).unwrap().len();
            let Message::WorldView(change) = message else {
                unreachable!()
            };
            mirror.apply(*change);
        }
    }
    bytes
}

#[test]
fn a_player_mirrors_what_their_side_sees_and_nothing_in_the_fog() {
    let mut host = WorldHost::new(29);
    let (mut player, world_end) = local_connection();
    host.connect(Box::new(world_end));
    player.send(&Message::EnterWorld {
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: WORLD_PROTOCOL,
        player: PlayerKey::new_random(),
        color: None,
        nickname: None,
    });
    let team = Team::Azure;
    let mut mirror = WorldMirror::default();
    let mut bytes = 0;
    let minute_of_ticks = 60 * 20;
    for _ in 0..minute_of_ticks {
        host.step(SIMULATION_TICK);
        bytes += follow(&mut mirror, &mut player);
    }
    let tick = host.tick();
    let seen = things_in_view(host.world(), team);
    assert!(mirror.tick <= tick);
    assert_eq!(mirror.things, seen);
    assert_eq!(mirror.bounds, Some(map_bounds()));
    assert!(mirror.things.values().any(|thing| thing.team == Some(team)));
    let world = host.world();
    let enemy_base = world
        .query::<(&SimId, &Team, &Building)>()
        .iter(world)
        .find(|(_, team, building)| {
            **team == Team::Crimson && building.kind == BuildingKind::CommandCenter
        })
        .map(|(id, ..)| *id)
        .expect("the world has a computer side");
    assert!(
        !mirror.things.contains_key(&enemy_base),
        "seen through the fog"
    );
    println!("a minute of a world's view: {bytes} bytes");

    let tank = mirror
        .things
        .values()
        .find(|thing| thing.team == Some(team) && thing.thing == Thing::Unit(UnitKind::Tank))
        .copied()
        .expect("the player sees their tank");
    let goal = rimefront_sim::world::map::world_to_cell(tank.position()) + IVec2::new(0, -12);
    player.send(&Message::Orders {
        commands: vec![PlayerCommand::Ground {
            units: vec![tank.id],
            goal,
            order: GroundOrder::Move,
            queued: false,
            refinery: None,
            together: false,
        }],
    });
    let ten_seconds_of_ticks = 10 * 20;
    let mut moving_bytes = 0;
    for _ in 0..ten_seconds_of_ticks {
        host.step(SIMULATION_TICK);
        moving_bytes += follow(&mut mirror, &mut player);
    }
    assert_ne!(
        mirror.things[&tank.id], tank,
        "the mirrored tank never moved"
    );
    println!("ten seconds of a tank driving: {moving_bytes} bytes");
}

#[test]
fn a_player_is_shown_where_a_unit_in_sight_fell() {
    let mut host = WorldHost::new(29);
    let (mut player, _) = enter(&mut host);
    let world = host.world();
    let (_, tank_position) = own_unit(world, Team::Azure, UnitKind::Tank);
    let fallen_at = tank_position + Vec3::new(3.0, 0.0, 0.0);
    let mut commands = world.commands();
    let fallen = spawn_unit(&mut commands, UnitKind::Tank, Team::Crimson, fallen_at, 0.0);
    world.flush();
    world.get_mut::<Health>(fallen).unwrap().current = 0.0;

    let mut effects = Vec::new();
    for _ in 0..4 {
        host.step(SIMULATION_TICK);
        for arrival in player.drain() {
            if let Arrival::Message(Message::WorldView(change)) = arrival {
                effects.extend(change.effects);
            }
        }
    }
    let shown = effects.iter().find_map(|effect| match *effect {
        Effect::Fell { unit, team, at, .. } => Some((unit, team, at.position())),
        _ => None,
    });
    let (unit, team, at) = shown.expect("the fall was not shown");
    assert_eq!((unit, team), (UnitKind::Tank, Team::Crimson));
    assert!(at.xz().distance(fallen_at.xz()) < 0.5);
}

#[test]
fn a_player_is_shown_the_shots_and_blasts_of_a_fight_in_sight() {
    let mut host = WorldHost::new(29);
    let (mut player, _) = enter(&mut host);
    let world = host.world();
    let tank_position = world
        .query::<(&Unit, &Team, &Transform)>()
        .iter(world)
        .find(|(unit, team, _)| **team == Team::Azure && unit.0 == UnitKind::Tank)
        .map(|(.., transform)| transform.translation)
        .expect("the player has a tank");
    let mut commands = world.commands();
    spawn_unit(
        &mut commands,
        UnitKind::Tank,
        Team::Crimson,
        tank_position + Vec3::new(4.0, 0.0, 0.0),
        0.0,
    );
    world.flush();

    let mut effects = Vec::new();
    for _ in 0..3 * 20 {
        host.step(SIMULATION_TICK);
        for arrival in player.drain() {
            if let Arrival::Message(Message::WorldView(change)) = arrival {
                effects.extend(change.effects);
            }
        }
    }
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Shot(shot) if shot.look == ShotLook::Shell)),
        "no shell shown"
    );
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, Effect::Blast { .. })),
        "no blast shown"
    );
}

fn own_unit(world: &mut World, team: Team, kind: UnitKind) -> (Entity, Vec3) {
    world
        .query::<(Entity, &Unit, &Team, &Transform)>()
        .iter(world)
        .find(|(_, unit, owner, _)| **owner == team && unit.0 == kind)
        .map(|(entity, .., transform)| (entity, transform.translation))
        .expect("the side has the unit")
}

fn entered_with_mirror(host: &mut WorldHost) -> (LocalConnection, WorldMirror) {
    let (mut player, _) = enter(host);
    let mut mirror = WorldMirror::default();
    host.step(SIMULATION_TICK);
    follow(&mut mirror, &mut player);
    (player, mirror)
}

fn run(host: &mut WorldHost, secs: usize, mirror: &mut WorldMirror, player: &mut LocalConnection) {
    for _ in 0..secs * 20 {
        host.step(SIMULATION_TICK);
        follow(mirror, player);
    }
}

const HOUR_OF_TICKS: u64 = 3600 * 20;

/// Ages of an hour that turn at one o'clock: the first turns an hour into the world.
fn ages_of_an_hour() -> AgeSchedule {
    AgeSchedule {
        age: Era::Antiquity,
        since: 0,
        era_hours: 1,
        turn_hour: 1,
        first: Era::Antiquity,
        finale_hours: 1,
    }
}

fn jump_to(host: &mut WorldHost, tick: u64) {
    host.world().resource_mut::<SimulationTick>().0 = tick;
}

fn ages_of_units(host: &mut WorldHost, team: Team) -> Vec<Era> {
    let world = host.world();
    let mut ages: Vec<Era> = world
        .query::<(&Unit, &Team)>()
        .iter(world)
        .filter(|(_, owner)| **owner == team)
        .map(|(unit, _)| unit.0.era())
        .collect();
    ages.sort();
    ages.dedup();
    ages
}

fn credits_of(host: &mut WorldHost, team: Team) -> i32 {
    host.world().resource::<Economies>().of(team).credits
}

fn set_credits(host: &mut WorldHost, team: Team, credits: i32) {
    host.world()
        .resource_mut::<Economies>()
        .of_mut(team)
        .credits = credits;
}

fn promotions_told(mirror: &WorldMirror) -> Option<(u32, u32)> {
    mirror.told.iter().find_map(|news| match *news {
        SideNews::PromotedWithTheAge {
            promoted,
            unpromoted,
        } => Some((promoted, unpromoted)),
        _ => None,
    })
}

/// What a returning player is told from the moment they enter.
fn welcomed_back(host: &mut WorldHost, key: &PlayerKey) -> WorldMirror {
    let (mut back, world_end) = local_connection();
    host.connect(Box::new(world_end));
    back.send(&Message::EnterWorld {
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: WORLD_PROTOCOL,
        player: key.clone(),
        color: None,
        nickname: None,
    });
    let mut mirror = WorldMirror::default();
    run(host, 1, &mut mirror, &mut back);
    mirror
}

#[test]
fn a_world_starts_in_its_first_age_and_tells_its_players_when_the_ages_turn() {
    let mut host = WorldHost::with_ages(29, Some(ages_of_an_hour()));
    let (mut player, world_end) = local_connection();
    host.connect(Box::new(world_end));
    player.send(&Message::EnterWorld {
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: WORLD_PROTOCOL,
        player: PlayerKey::new_random(),
        color: None,
        nickname: None,
    });
    host.step(SIMULATION_TICK);
    let ages = player
        .drain()
        .into_iter()
        .find_map(|arrival| match arrival {
            Arrival::Message(Message::Entered { ages, .. }) => Some(ages),
            _ => None,
        });
    assert_eq!(ages, Some(Some(ages_of_an_hour())));
    assert_eq!(ages_of_units(&mut host, Team::Azure), vec![Era::Antiquity]);
    jump_to(&mut host, HOUR_OF_TICKS - 20);
    let mut mirror = WorldMirror::default();
    run(&mut host, 2, &mut mirror, &mut player);
    let next = Era::Antiquity.next_playable().unwrap();
    assert_eq!(host.era(), next);
    assert!(mirror.told.contains(&SideNews::AgeTurned(next)));
    let world = host.world();
    assert!(world.resource::<Production>().allows(
        Team::Azure,
        BuildItem::Unit(UnitKind::Rifleman.in_era(next).unwrap())
    ));
}

#[test]
fn when_the_age_turns_the_world_promotes_late_comers_for_free_and_absent_sides_as_they_can_pay() {
    let mut host = WorldHost::with_ages(29, Some(ages_of_an_hour()));
    let rich_key = PlayerKey::new_random();
    let poor_key = PlayerKey::new_random();
    let (rich_visit, rich) = enter_as(&mut host, &rich_key);
    let (poor_visit, poor) = enter_as(&mut host, &poor_key);
    drop((rich_visit, poor_visit));
    jump_to(&mut host, HOUR_OF_TICKS * 8 / 10);
    let (mut late_player, late) = enter(&mut host);
    let mut late_mirror = WorldMirror::default();
    set_credits(&mut host, rich, 100_000);
    set_credits(&mut host, poor, 0);
    let late_credits = credits_of(&mut host, late);
    jump_to(&mut host, HOUR_OF_TICKS - 20);
    run(&mut host, 3, &mut late_mirror, &mut late_player);
    assert_eq!(host.era(), Era::Antiquity.next_playable().unwrap());

    assert_eq!(
        ages_of_units(&mut host, late),
        vec![Era::Antiquity.next_playable().unwrap()]
    );
    assert!(
        credits_of(&mut host, late) >= late_credits,
        "a late comer paid"
    );
    let (promoted, unpromoted) = promotions_told(&late_mirror).expect("the late comer was told");
    assert!(promoted > 0);
    assert_eq!(unpromoted, 0);

    assert_eq!(
        ages_of_units(&mut host, rich),
        vec![Era::Antiquity.next_playable().unwrap()]
    );
    assert!(
        credits_of(&mut host, rich) < 100_000,
        "the rich side paid nothing"
    );
    assert_eq!(ages_of_units(&mut host, poor), vec![Era::Antiquity]);
    assert_eq!(credits_of(&mut host, poor), 0);

    let (promoted, unpromoted) =
        promotions_told(&welcomed_back(&mut host, &rich_key)).expect("the rich side was told");
    assert!(promoted > 0);
    assert_eq!(unpromoted, 0);
    let (promoted, unpromoted) =
        promotions_told(&welcomed_back(&mut host, &poor_key)).expect("the poor side was told");
    assert_eq!(promoted, 0);
    assert!(unpromoted > 0);
}

#[test]
fn a_nickname_is_kept_short_and_clean() {
    assert_eq!(kept_nickname("  Kowalski  "), Some("Kowalski".into()));
    assert_eq!(kept_nickname("a\u{7}b\nc"), Some("abc".into()));
    assert_eq!(kept_nickname("   "), None);
    assert_eq!(kept_nickname("ab\u{202E}cd\u{200B}"), Some("abcd".into()));
    assert_eq!(
        kept_nickname("Žluťoučký kůň pěl ódy").map(|name| name.chars().count()),
        Some(LONGEST_NICKNAME)
    );
}

#[test]
fn the_level_side_nobody_took_yet_is_promoted_for_its_first_player() {
    let mut host = WorldHost::with_ages(29, Some(ages_of_an_hour()));
    jump_to(&mut host, HOUR_OF_TICKS - 20);
    for _ in 0..40 {
        host.step(SIMULATION_TICK);
    }
    let now = host.era();
    assert_ne!(now, Era::Antiquity);
    let (_first, first) = enter(&mut host);
    assert_eq!(first, Team::Azure);
    assert_eq!(ages_of_units(&mut host, first), vec![now]);
}

#[test]
fn a_resumed_world_is_in_the_age_of_its_tick_without_turning_it_again() {
    let directory = scratch_directory("ages");
    let mut host = WorldHost::with_ages(29, Some(ages_of_an_hour()));
    let (_first, first) = enter(&mut host);
    jump_to(&mut host, HOUR_OF_TICKS * 9 / 10);
    let (_late, late) = enter(&mut host);
    host.keep_in(WorldStore::at(&directory), Duration::from_secs(3600))
        .unwrap();
    let saved = WorldStore::at(&directory).load().unwrap().unwrap();
    assert_eq!(saved.ages(), Some(ages_of_an_hour()));
    assert_eq!(saved.hosting().late_in_the_age, vec![late]);

    jump_to(&mut host, HOUR_OF_TICKS);
    host.step(SIMULATION_TICK);
    let turned = host.world().resource::<AgeTurned>().0;
    assert!(turned.is_some());
    for _ in 0..20 {
        host.step(SIMULATION_TICK);
    }
    host.save().unwrap();
    let saved = WorldStore::at(&directory).load().unwrap().unwrap();
    assert_eq!(saved.age_turned(), turned);
    let mut resumed = WorldHost::resume(&saved);
    assert_eq!(resumed.era(), Era::Antiquity.next_playable().unwrap());
    resumed.step(SIMULATION_TICK);
    let world = resumed.world();
    assert_eq!(
        world.resource::<Production>().era(),
        Era::Antiquity.next_playable().unwrap()
    );
    assert_eq!(
        world.resource::<AgeTurned>().0,
        turned,
        "the age turned again"
    );
    assert!(
        world.resource::<Production>().allows(
            first,
            BuildItem::Unit(
                UnitKind::Rifleman
                    .in_era(Era::Antiquity.next_playable().unwrap())
                    .unwrap()
            )
        )
    );
    let (_newcomer, newcomer) = enter(&mut resumed);
    assert_eq!(
        ages_of_units(&mut resumed, newcomer),
        vec![Era::Antiquity.next_playable().unwrap()]
    );
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_player_is_shown_the_crystal_mined_in_sight() {
    let mut host = WorldHost::new(29);
    let (mut player, mut mirror) = entered_with_mirror(&mut host);
    let world = host.world();
    let (_, tank_position) = own_unit(world, Team::Azure, UnitKind::Tank);
    let mut commands = world.commands();
    spawn_unit(
        &mut commands,
        UnitKind::Harvester,
        Team::Azure,
        tank_position,
        0.0,
    );
    world.flush();
    run(&mut host, 30, &mut mirror, &mut player);

    assert!(!mirror.crystal.is_empty(), "no mining shown");
    let map = host.world().resource::<GameMap>();
    for (&(x, y), &amount) in &mirror.crystal {
        assert_eq!(map.crystal_at(IVec2::new(x, y)), amount);
    }
}

#[test]
fn an_enemy_structure_stays_as_last_seen_once_out_of_sight() {
    let mut host = WorldHost::new(29);
    let (mut player, mut mirror) = entered_with_mirror(&mut host);
    let world = host.world();
    let (scout, scout_position) = own_unit(world, Team::Azure, UnitKind::Scout);
    let far_off = scout_position + Vec3::new(0.0, 0.0, -30.0);
    world.get_mut::<Transform>(scout).unwrap().translation = far_off;
    let origin = world_to_cell(far_off) + IVec2::new(2, 0);
    let outpost = world.resource_scope(|world, mut map: Mut<GameMap>| {
        let mut commands = world.commands();
        spawn_building(
            &mut commands,
            &mut map,
            BuildingKind::PowerPlant,
            Team::Crimson,
            origin,
        )
    });
    world.flush();
    let outpost_shown = |mirror: &WorldMirror| {
        mirror.things.values().any(|thing| {
            thing.thing
                == Thing::Building {
                    kind: BuildingKind::PowerPlant,
                    origin,
                }
        })
    };
    run(&mut host, 1, &mut mirror, &mut player);
    assert!(outpost_shown(&mirror), "the scout never saw the outpost");

    host.world().despawn(scout);
    run(&mut host, 2, &mut mirror, &mut player);
    assert!(
        outpost_shown(&mirror),
        "the outpost went with the scout's sight"
    );
    host.world().despawn(outpost);
    run(&mut host, 1, &mut mirror, &mut player);
    assert!(!outpost_shown(&mirror), "a destroyed outpost still shown");
}

#[test]
fn a_player_builds_in_a_world_from_what_their_side_is_shown() {
    let mut host = WorldHost::new(29);
    let (mut player, world_end) = local_connection();
    host.connect(Box::new(world_end));
    player.send(&Message::EnterWorld {
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: WORLD_PROTOCOL,
        player: PlayerKey::new_random(),
        color: None,
        nickname: None,
    });
    let mut mirror = WorldMirror::default();
    host.step(SIMULATION_TICK);
    follow(&mut mirror, &mut player);
    let power_plant = BuildItem::Structure(BuildingKind::PowerPlant);
    player.send(&Message::Orders {
        commands: vec![PlayerCommand::Enqueue {
            item: power_plant,
            copies: 1,
        }],
    });
    for _ in 0..1 + TICKS_PER_VIEW {
        host.step(SIMULATION_TICK);
    }
    follow(&mut mirror, &mut player);
    assert_eq!(mirror.side.lanes[0].queue, [power_plant]);

    let build_ticks = (power_plant.build_secs() * 20.0) as usize + 40;
    for _ in 0..build_ticks {
        host.step(SIMULATION_TICK);
        follow(&mut mirror, &mut player);
    }
    assert_eq!(mirror.side.lanes[0].ready, Some(BuildingKind::PowerPlant));
    assert!(mirror.told.contains(&SideNews::Finished(power_plant)));

    let origin = free_site_near_base(host.world(), Team::Azure, BuildingKind::PowerPlant);
    player.send(&Message::Orders {
        commands: vec![PlayerCommand::PlaceStructure {
            kind: BuildingKind::PowerPlant,
            origin,
        }],
    });
    host.step(SIMULATION_TICK);
    host.step(SIMULATION_TICK);
    host.step(SIMULATION_TICK);
    follow(&mut mirror, &mut player);
    assert_eq!(mirror.side.lanes[0], Default::default());
    let placed = Thing::Building {
        kind: BuildingKind::PowerPlant,
        origin,
    };
    assert!(mirror.things.values().any(|thing| thing.thing == placed));
}

type PlacementParams = (
    Res<'static, GameMap>,
    Res<'static, Intel>,
    Query<'static, 'static, (&'static Building, &'static Team)>,
    Query<'static, 'static, &'static Transform, With<Unit>>,
);

fn free_site_near_base(world: &mut World, team: Team, kind: BuildingKind) -> IVec2 {
    let mut state: SystemState<PlacementParams> = SystemState::new(world);
    let (map, intel, buildings, units) = state.get(world).expect("the world has a map");
    let context = placement_context(&map, team, intel.vision(team), &buildings, &units);
    let base = context.own_buildings[0].0;
    (-8..=8)
        .flat_map(|y| (-8..=8).map(move |x| base + IVec2::new(x, y)))
        .find(|&origin| context.can_place(kind, origin))
        .expect("room to build by the base")
}

fn entered(player: &mut LocalConnection) -> Option<Team> {
    player
        .drain()
        .into_iter()
        .find_map(|arrival| match arrival {
            Arrival::Message(Message::Entered { team, .. }) => Some(team),
            _ => None,
        })
}

fn enter(host: &mut WorldHost) -> (LocalConnection, Team) {
    enter_as(host, &PlayerKey::new_random())
}

fn enter_as(host: &mut WorldHost, key: &PlayerKey) -> (LocalConnection, Team) {
    let (mut player, world_end) = local_connection();
    host.connect(Box::new(world_end));
    player.send(&Message::EnterWorld {
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: WORLD_PROTOCOL,
        player: key.clone(),
        color: None,
        nickname: None,
    });
    host.step(SIMULATION_TICK);
    let team = entered(&mut player).expect("the world let the player in");
    (player, team)
}

fn was_refused(player: &mut LocalConnection) -> bool {
    player
        .drain()
        .into_iter()
        .any(|arrival| matches!(arrival, Arrival::Message(Message::Refused { .. })))
}

#[test]
fn a_returning_player_commands_their_side_again() {
    let mut host = WorldHost::new(29);
    let key = PlayerKey::new_random();
    let (_other, _) = enter(&mut host);
    let (first_visit, team) = enter_as(&mut host, &key);
    drop(first_visit);
    host.step(SIMULATION_TICK);
    assert_eq!(host.player_count(), 1);

    let (_second_visit, team_again) = enter_as(&mut host, &key);
    assert_eq!(team_again, team);
}

#[test]
fn a_side_whose_player_is_away_rests_at_home_and_neither_mines_nor_builds() {
    let mut host = WorldHost::new(29);
    host.set_absence_rules(AbsenceRules {
        shelter_after: Duration::from_secs(2),
        ..AbsenceRules::default()
    });
    let (mut player, mut mirror) = entered_with_mirror(&mut host);
    let team = Team::Azure;
    let world = host.world();
    let refinery = free_site_near_base(world, team, BuildingKind::Refinery);
    world.resource_scope(|world, mut map: Mut<GameMap>| {
        let mut commands = world.commands();
        spawn_building(
            &mut commands,
            &mut map,
            BuildingKind::Refinery,
            team,
            refinery,
        );
    });
    world.flush();
    let barracks = free_site_near_base(world, team, BuildingKind::Barracks);
    let (tank, tank_position) = own_unit(world, team, UnitKind::Tank);
    let tank_id = *world.get::<SimId>(tank).unwrap();
    world.resource_scope(|world, mut map: Mut<GameMap>| {
        let mut commands = world.commands();
        spawn_building(
            &mut commands,
            &mut map,
            BuildingKind::Barracks,
            team,
            barracks,
        );
        spawn_unit(&mut commands, UnitKind::Harvester, team, tank_position, 0.0);
    });
    world.flush();
    let home = world_to_cell(tank_position);
    player.send(&Message::Orders {
        commands: vec![PlayerCommand::Ground {
            units: vec![tank_id],
            goal: home + IVec2::new(0, -20),
            order: GroundOrder::Move,
            queued: false,
            refinery: None,
            together: false,
        }],
    });
    run(&mut host, 20, &mut mirror, &mut player);
    player.send(&Message::Orders {
        commands: vec![PlayerCommand::Enqueue {
            item: BuildItem::Unit(UnitKind::Rifleman),
            copies: 1,
        }],
    });
    run(&mut host, 1, &mut mirror, &mut player);
    let units_of = |host: &mut WorldHost| {
        let world = host.world();
        world
            .query_filtered::<&Team, With<Unit>>()
            .iter(world)
            .filter(|&&owner| owner == team)
            .count()
    };
    let units_when_left = units_of(&mut host);
    drop(player);

    for _ in 0..60 * 20 {
        host.step(SIMULATION_TICK);
    }
    assert!(host.world().resource::<Shelter>().covers(team));
    let economy = |host: &mut WorldHost| {
        let economy = host.world().resource::<Economies>().of(team);
        (economy.harvested, economy.credits)
    };
    let resting = economy(&mut host);
    for _ in 0..30 * 20 {
        host.step(SIMULATION_TICK);
    }
    assert_eq!(economy(&mut host), resting, "mined or spent while away");
    assert_eq!(units_of(&mut host), units_when_left, "built while away");
    let world = host.world();
    let tank_cell = world_to_cell(world.get::<Transform>(tank).unwrap().translation);
    let command_center = world
        .query::<(&Building, &Team)>()
        .iter(world)
        .find(|(building, owner)| **owner == team && building.kind == BuildingKind::CommandCenter)
        .map(|(building, _)| building.origin)
        .expect("the side has its Command Center");
    assert!(
        (tank_cell - command_center).as_vec2().length() < 12.0,
        "the tank stayed at {tank_cell}, its Command Center at {command_center}"
    );
    let resting = world
        .query::<(&Harvester, &Team)>()
        .iter(world)
        .filter(|(_, owner)| **owner == team)
        .map(|(harvester, _)| (harvester.cargo, harvester.state))
        .collect::<Vec<_>>();
    assert!(!resting.is_empty());
    for (cargo, state) in resting {
        assert_eq!(cargo, 0);
        assert!(
            matches!(state, HarvestState::SeekingField),
            "a harvester still {state:?}"
        );
    }
}

#[test]
fn the_side_of_a_player_away_for_a_while_is_sheltered_until_they_return() {
    let mut host = WorldHost::new(29);
    host.set_absence_rules(AbsenceRules {
        shelter_after: Duration::from_secs(2),
        ..AbsenceRules::default()
    });
    let key = PlayerKey::new_random();
    let (visit, team) = enter_as(&mut host, &key);
    drop(visit);
    let sheltered = |host: &mut WorldHost| host.world().resource::<Shelter>().covers(team);
    for _ in 0..20 {
        host.step(SIMULATION_TICK);
    }
    assert!(!sheltered(&mut host), "sheltered at once");
    for _ in 0..30 {
        host.step(SIMULATION_TICK);
    }
    assert!(sheltered(&mut host), "never sheltered");

    let attacker_key = PlayerKey::new_random();
    let (mut attacker, world_end) = local_connection();
    host.connect(Box::new(world_end));
    attacker.send(&Message::EnterWorld {
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: WORLD_PROTOCOL,
        player: attacker_key.clone(),
        color: None,
        nickname: None,
    });
    let mut mirror = WorldMirror::default();
    run(&mut host, 1, &mut mirror, &mut attacker);
    assert_eq!(
        mirror.sheltered,
        [team],
        "the newcomer was not shown the shelter"
    );
    let attacking = host.sides_of_players[&attacker_key];
    let world = host.world();
    let (_, target_id) = world
        .query::<(&Team, &SimId)>()
        .iter(world)
        .find(|(owner, _)| **owner == team)
        .map(|(owner, id)| (*owner, *id))
        .expect("the sheltered side has something");
    let (tank, _) = own_unit(world, attacking, UnitKind::Tank);
    let tank_id = *world.get::<SimId>(tank).unwrap();
    attacker.send(&Message::Orders {
        commands: vec![PlayerCommand::Attack {
            units: vec![tank_id],
            target: target_id,
        }],
    });
    run(&mut host, 1, &mut mirror, &mut attacker);
    assert!(
        mirror.told.contains(&SideNews::Sheltered),
        "the attacker was not told why"
    );

    let (_back, _) = enter_as(&mut host, &key);
    run(&mut host, 1, &mut mirror, &mut attacker);
    assert!(
        mirror.sheltered.is_empty(),
        "the shelter was not lifted for others to see"
    );
    assert!(
        !sheltered(&mut host),
        "still sheltered after the player came back"
    );
}

fn offer_alliance(host: &mut WorldHost, player: &LocalConnection, to: Team) {
    player.send(&Message::Orders {
        commands: vec![PlayerCommand::OfferAlliance { to }],
    });
    for _ in 0..TICKS_PER_VIEW {
        host.step(SIMULATION_TICK);
    }
}

/// A world already in its finale, which lasts a day.
fn finale_world(directory: &std::path::Path) -> WorldHost {
    let ages = AgeSchedule {
        age: Era::FINAL,
        since: 0,
        era_hours: 1,
        turn_hour: 1,
        first: Era::FINAL,
        finale_hours: 24,
    };
    let mut host = WorldHost::with_ages(29, Some(ages));
    host.keep_in(WorldStore::at(directory), Duration::from_secs(3600))
        .unwrap();
    host
}

fn raise_a_project(host: &mut WorldHost, team: Team) -> Entity {
    let world = host.world();
    let site = free_site_near_base(world, Team::Azure, BuildingKind::Project);
    let project = world.resource_scope(|world, mut map: Mut<GameMap>| {
        let mut commands = world.commands();
        spawn_building(&mut commands, &mut map, BuildingKind::Project, team, site)
    });
    world.flush();
    project
}

fn look_at_the_projects(host: &mut WorldHost) {
    for _ in 0..TICKS_BETWEEN_LOOKS_AT_COMPUTER_SIDES {
        host.step(SIMULATION_TICK);
    }
}

fn refusals(player: &mut LocalConnection) -> Vec<String> {
    player
        .drain()
        .into_iter()
        .filter_map(|arrival| match arrival {
            Arrival::Message(Message::Refused { reason }) => Some(reason),
            _ => None,
        })
        .collect()
}

#[test]
fn a_project_held_half_a_day_wins_the_world_and_a_new_one_grows() {
    let directory = scratch_directory("finale_won");
    let mut host = finale_world(&directory);
    let (mut player, team) = enter(&mut host);
    raise_a_project(&mut host, team);
    look_at_the_projects(&mut host);
    let now = host.tick();
    jump_to(&mut host, now + ticks_in(PROJECT_HELD_TO_WIN));
    look_at_the_projects(&mut host);
    let told = refusals(&mut player);
    assert!(
        told.iter().any(|reason| reason.contains("won by Player 0")),
        "{told:?}"
    );
    let hall = hall_of_fame::read(&directory).unwrap();
    assert_eq!(hall.len(), 1);
    assert_eq!(hall[0].map_seed, 29);
    assert_eq!(hall[0].places[0][0].name, "Player 0");
    assert_eq!(host.world().resource::<ActiveLevel>().0.map_seed, 30);
    assert!(host.tick() < 20, "the next world starts anew");
    host.save().unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_finale_without_a_winner_ranks_the_projects_by_how_long_they_stood() {
    let directory = scratch_directory("finale_over");
    let mut host = finale_world(&directory);
    let (_first, first) = enter(&mut host);
    let (_second, second) = enter(&mut host);
    let short = raise_a_project(&mut host, second);
    raise_a_project(&mut host, first);
    look_at_the_projects(&mut host);
    let now = host.tick();
    jump_to(&mut host, now + 3600 * 20);
    host.world().get_mut::<Health>(short).unwrap().current = 0.0;
    look_at_the_projects(&mut host);
    jump_to(&mut host, 24 * 3600 * 20);
    look_at_the_projects(&mut host);
    let hall = hall_of_fame::read(&directory).unwrap();
    let places: Vec<&str> = hall[0]
        .places
        .iter()
        .map(|camp| camp[0].name.as_str())
        .collect();
    let name = |team: Team| format!("Player {}", team.index());
    assert_eq!(places, [name(first), name(second)]);
    host.save().unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn a_project_does_not_count_while_its_side_rests_away() {
    let directory = scratch_directory("finale_away");
    let mut host = finale_world(&directory);
    host.set_absence_rules(AbsenceRules {
        shelter_after: Duration::from_secs(1),
        ..AbsenceRules::default()
    });
    let key = PlayerKey::new_random();
    let (visit, team) = enter_as(&mut host, &key);
    raise_a_project(&mut host, team);
    drop(visit);
    for _ in 0..3 * TICKS_BETWEEN_LOOKS_AT_COMPUTER_SIDES {
        host.step(SIMULATION_TICK);
    }
    let now = host.tick();
    jump_to(&mut host, now + ticks_in(PROJECT_HELD_TO_WIN) + 100);
    look_at_the_projects(&mut host);
    assert_eq!(
        host.world().resource::<ActiveLevel>().0.map_seed,
        29,
        "won by resting away"
    );
    assert!(hall_of_fame::read(&directory).unwrap().is_empty());
    host.save().unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn alliances_close_in_the_finale() {
    let directory = scratch_directory("finale_alliances");
    let mut host = finale_world(&directory);
    let (one, _) = enter(&mut host);
    let (_two, two) = enter(&mut host);
    let (mut mirror, mut watching) = (WorldMirror::default(), one);
    offer_alliance(&mut host, &watching, two);
    run(&mut host, 1, &mut mirror, &mut watching);
    assert!(mirror.told.contains(&SideNews::AlliancesClosed));
    host.save().unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn an_alliance_grows_no_larger_than_a_third_of_the_players() {
    let mut host = WorldHost::new(29);
    let (mut one, a) = enter(&mut host);
    let (two, b) = enter(&mut host);
    let (_three, c) = enter(&mut host);
    offer_alliance(&mut host, &one, b);
    offer_alliance(&mut host, &two, a);
    assert!(!host.world().resource::<Diplomacy>().hostile(a, b));
    let mut mirror = WorldMirror::default();
    offer_alliance(&mut host, &one, c);
    run(&mut host, 1, &mut mirror, &mut one);
    assert!(mirror.told.contains(&SideNews::AllianceTooLarge(2)));
}

#[test]
fn two_players_who_offer_each_other_an_alliance_become_allies_until_one_leaves() {
    let mut host = WorldHost::new(29);
    let (mut first, first_team) = enter(&mut host);
    let (second, second_team) = enter(&mut host);
    let hostile = |host: &mut WorldHost| {
        host.world()
            .resource::<Diplomacy>()
            .hostile(first_team, second_team)
    };
    let mut mirror = WorldMirror::default();
    run(&mut host, 1, &mut mirror, &mut first);
    assert!(hostile(&mut host), "players start as enemies");
    assert!(mirror.players.contains(&second_team));

    offer_alliance(&mut host, &first, second_team);
    assert!(hostile(&mut host), "one offer made allies");
    offer_alliance(&mut host, &second, first_team);
    assert!(!hostile(&mut host), "both offers made no alliance");
    follow(&mut mirror, &mut first);
    assert_eq!(mirror.allies, [second_team]);
    assert!(mirror.told.contains(&SideNews::AllianceFormed(second_team)));

    let directory = scratch_directory("allied_world");
    host.keep_in(WorldStore::at(&directory), Duration::from_secs(60))
        .unwrap();
    let saved = WorldStore::at(&directory).load().unwrap().unwrap();
    let mut resumed = WorldHost::resume(&saved);
    assert!(
        !hostile(&mut resumed),
        "the alliance did not outlast a restart"
    );
    std::fs::remove_dir_all(&directory).unwrap();

    second.send(&Message::Orders {
        commands: vec![PlayerCommand::LeaveAlliance],
    });
    run(&mut host, 1, &mut mirror, &mut first);
    assert!(hostile(&mut host), "leaving kept the alliance");
    assert!(mirror.allies.is_empty());
    assert!(mirror.told.contains(&SideNews::AllianceLeft(second_team)));
}

#[test]
fn a_player_back_after_a_while_away_is_told_what_their_side_lost() {
    let mut host = WorldHost::new(29);
    host.set_absence_rules(AbsenceRules {
        shelter_after: Duration::from_secs(2),
        ..AbsenceRules::default()
    });
    let key = PlayerKey::new_random();
    let (visit, team) = enter_as(&mut host, &key);
    drop(visit);
    host.step(SIMULATION_TICK);
    let world = host.world();
    let (tank, _) = own_unit(world, team, UnitKind::Tank);
    world.get_mut::<Health>(tank).unwrap().current = 0.0;
    for _ in 0..3 * 20 {
        host.step(SIMULATION_TICK);
    }
    let (mut back, _) = enter_as(&mut host, &key);
    let mut mirror = WorldMirror::default();
    run(&mut host, 1, &mut mirror, &mut back);
    let report = mirror.told.iter().find_map(|news| match news {
        SideNews::WelcomeBack(report) => Some(*report),
        _ => None,
    });
    let report = report.expect("the player was not welcomed back");
    assert_eq!(
        report.losses,
        Some(AwayLosses {
            structures: 0,
            units: 1
        })
    );
}

#[test]
fn a_side_long_away_decays_and_frees_its_site() {
    let mut host = WorldHost::new(29);
    host.set_absence_rules(AbsenceRules {
        shelter_after: Duration::from_secs(1),
        decay_after: Duration::from_secs(2),
        decay_over: Duration::from_secs(3),
    });
    let (_first, _) = enter(&mut host);
    let key = PlayerKey::new_random();
    let (visit, team) = enter_as(&mut host, &key);
    let site = host.sites[&team];
    drop(visit);
    for _ in 0..3 * 20 {
        host.step(SIMULATION_TICK);
    }
    assert!(side_stands(host.world(), team), "decayed too soon");
    for _ in 0..4 * 20 {
        host.step(SIMULATION_TICK);
    }
    assert!(!side_stands(host.world(), team), "never decayed");
    let claimed = &host.world().resource::<StartingSites>().claimed;
    assert!(!claimed.contains(&site), "the site stayed claimed");
    assert!(!host.world().resource::<Shelter>().covers(team));

    let (_back, new_team) = enter_as(&mut host, &key);
    assert_eq!(new_team, team, "the side's number was not given out again");
    assert!(
        side_stands(host.world(), new_team),
        "the player was not given a new start"
    );
    assert!(host.sites.contains_key(&new_team));
}

fn scratch_directory(name: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!("rimefront_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    directory
}

fn standing(host: &mut WorldHost) -> Vec<(Team, String)> {
    let world = host.world();
    let mut things: Vec<(Team, String)> = world
        .query::<(&Team, Option<&Unit>, Option<&Building>)>()
        .iter(world)
        .filter_map(|(&team, unit, building)| match (unit, building) {
            (Some(unit), _) => Some((team, format!("{:?}", unit.0))),
            (None, Some(building)) => {
                Some((team, format!("{:?} {}", building.kind, building.origin)))
            }
            (None, None) => None,
        })
        .collect();
    things.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    things
}

#[test]
fn a_world_saved_in_the_background_goes_on_and_resumes_as_it_was_saved() {
    let directory = scratch_directory("background_save");
    let mut host = WorldHost::new(29);
    let (_player, _) = enter(&mut host);
    host.keep_in(WorldStore::at(&directory), Duration::from_secs(3600))
        .unwrap();
    for _ in 0..5 * 20 {
        host.step(SIMULATION_TICK);
    }
    let saved_at = host.tick();
    let standing_when_saved = standing(&mut host);
    host.save_in_background().unwrap();
    for _ in 0..5 * 20 {
        host.step(SIMULATION_TICK);
    }
    assert_eq!(host.tick(), saved_at + 5 * 20);
    let written = host.save_in_background().unwrap();
    assert!(
        written.chunks_written > 0,
        "the save in the background wrote nothing"
    );
    let mut store = WorldStore::at(&directory);
    std::thread::sleep(Duration::from_millis(200));
    let saved = store.load().unwrap().expect("a saved world");
    let mut resumed = WorldHost::resume(&saved);
    match saved.tick() {
        tick if tick == saved_at => assert_eq!(standing(&mut resumed), standing_when_saved),
        tick => assert_eq!(tick, host.tick(), "a save of neither tick"),
    }
}

#[test]
fn a_saved_world_resumes_with_its_sides_players_and_ground() {
    let directory = scratch_directory("resumed_world");
    let mut host = WorldHost::new(29);
    let key = PlayerKey::new_random();
    let (_first, _) = enter(&mut host);
    let (player, team) = enter_as(&mut host, &key);
    let world = host.world();
    let (_, tank_position) = own_unit(world, team, UnitKind::Tank);
    let mut commands = world.commands();
    spawn_unit(&mut commands, UnitKind::Harvester, team, tank_position, 0.0);
    world.flush();
    let power_plant = BuildItem::Structure(BuildingKind::PowerPlant);
    player.send(&Message::Orders {
        commands: vec![PlayerCommand::Enqueue {
            item: power_plant,
            copies: 1,
        }],
    });
    for _ in 0..20 * 20 {
        host.step(SIMULATION_TICK);
    }
    let first = host
        .keep_in(WorldStore::at(&directory), Duration::from_secs(60))
        .unwrap();
    assert_eq!(first.chunks_written, first.chunks);
    let quiet = host.save().unwrap();
    assert_eq!(
        quiet.chunks_written, 0,
        "an unchanged world wrote chunks again"
    );
    for _ in 0..5 * 20 {
        host.step(SIMULATION_TICK);
    }
    let later = host.save().unwrap();
    assert!(
        later.chunks_written < later.chunks,
        "every chunk written again"
    );
    println!(
        "a saved world: {} chunks in {} bytes; 5 s later {} chunks in {} bytes",
        first.chunks, first.bytes_written, later.chunks_written, later.bytes_written
    );

    let tick = host.tick();
    let before = standing(&mut host);
    let credits = host.world().resource::<Economies>().of(team).credits;
    let lane = host
        .world()
        .resource::<Production>()
        .lane(team, Lane::Structures)
        .queue
        .clone();
    let crystal = host.world().resource::<GameMap>().crystal_amounts();
    let explored = host
        .world()
        .resource::<Intel>()
        .vision(team)
        .explored_cells();

    let saved = WorldStore::at(&directory).load().unwrap().unwrap();
    let mut resumed = WorldHost::resume(&saved);
    assert_eq!(resumed.computer_sides, host.computer_sides);
    assert_eq!(resumed.tick(), tick);
    assert_eq!(standing(&mut resumed), before);
    let world = resumed.world();
    assert_eq!(world.resource::<Economies>().of(team).credits, credits);
    assert_eq!(
        world
            .resource::<Production>()
            .lane(team, Lane::Structures)
            .queue,
        lane
    );
    assert_eq!(world.resource::<GameMap>().crystal_amounts(), crystal);
    assert_eq!(
        world.resource::<Intel>().vision(team).explored_cells(),
        explored
    );

    let (mut back, world_end) = local_connection();
    resumed.connect(Box::new(world_end));
    back.send(&Message::EnterWorld {
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: WORLD_PROTOCOL,
        player: key.clone(),
        color: None,
        nickname: None,
    });
    for _ in 0..TICKS_PER_VIEW {
        resumed.step(SIMULATION_TICK);
    }
    assert_eq!(resumed.sides_of_players[&key], team);
    let mut mirror = WorldMirror::default();
    follow(&mut mirror, &mut back);
    assert!(
        !mirror.crystal.is_empty(),
        "the mined crystal was not shown"
    );
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn every_newcomer_has_a_computer_side_near() {
    let mut host = WorldHost::new(29);
    let level_computers = host.computer_sides.len();
    let _players: Vec<_> = (0..5).map(|_| enter(&mut host)).collect();
    assert!(
        host.computer_sides.len() > level_computers,
        "no computer side came"
    );
    for &site in host.sites.values() {
        let near = host
            .computer_sides
            .values()
            .any(|&computer| (computer - site).as_vec2().length() <= COMPUTER_NEIGHBOUR_REACH);
        assert!(near, "the newcomer at {site} has no computer side near");
    }
    let commanded: Vec<Team> = host
        .world()
        .resource::<AiCommanders>()
        .0
        .iter()
        .map(|ai| ai.team)
        .collect();
    for team in host.computer_sides.keys() {
        assert!(commanded.contains(team), "{team:?} has no commander");
    }
}

#[test]
fn a_fallen_computer_side_gives_up_its_commander_and_site() {
    let mut host = WorldHost::new(29);
    let _players: Vec<_> = (0..5).map(|_| enter(&mut host)).collect();
    let level_sides = Team::ALL.len();
    let (&team, &site) = host
        .computer_sides
        .iter()
        .find(|(team, _)| team.index() >= level_sides)
        .expect("a computer side came");
    let world = host.world();
    let everything: Vec<Entity> = world
        .query::<(Entity, &Team)>()
        .iter(world)
        .filter(|(_, owner)| **owner == team)
        .map(|(entity, _)| entity)
        .collect();
    for entity in everything {
        world.despawn(entity);
    }
    for _ in 0..TICKS_BETWEEN_LOOKS_AT_COMPUTER_SIDES + 1 {
        host.step(SIMULATION_TICK);
    }
    assert!(!host.computer_sides.contains_key(&team));
    let world = host.world();
    assert!(
        world
            .resource::<AiCommanders>()
            .0
            .iter()
            .all(|ai| ai.team != team)
    );
    assert!(!world.resource::<StartingSites>().claimed.contains(&site));
}

fn neutral_sites(host: &mut WorldHost) -> Vec<(SimId, Thing)> {
    let world = host.world();
    world
        .query_filtered::<(&SimId, &Building), With<UnclaimedSite>>()
        .iter(world)
        .map(|(id, building)| {
            let site = Thing::Building {
                kind: building.kind,
                origin: building.origin,
            };
            (*id, site)
        })
        .collect()
}

fn origin_of(thing: Thing) -> IVec2 {
    match thing {
        Thing::Building { origin, .. } => origin,
        Thing::Unit(_) => unreachable!("a site is a structure"),
    }
}

#[test]
fn neutral_sites_stand_in_the_ground_a_world_widens_by() {
    let mut host = WorldHost::new(29);
    let _players: Vec<_> = (0..5).map(|_| enter(&mut host)).collect();
    let sites = neutral_sites(&mut host);
    assert!(
        sites.len() >= 3,
        "the widened ground has {} neutral sites",
        sites.len()
    );
    let bases: Vec<IVec2> = host
        .sites
        .values()
        .chain(host.computer_sides.values())
        .copied()
        .collect();
    for &(_, site) in &sites {
        for base in &bases {
            let apart = (origin_of(site) - *base).as_vec2().length();
            assert!(apart > 12.0, "{site:?} stands {apart} cells from a base");
        }
    }
}

#[test]
fn a_player_is_shown_a_neutral_site_once_their_side_explored_it() {
    let mut host = WorldHost::new(29);
    let (mut player, mut mirror) = entered_with_mirror(&mut host);
    let _newcomers: Vec<_> = (0..3).map(|_| enter(&mut host)).collect();
    let (id, site) = neutral_sites(&mut host).remove(0);
    assert!(
        !mirror.things.contains_key(&id),
        "shown before it was explored"
    );
    let world = host.world();
    let (scout, _) = own_unit(world, Team::Azure, UnitKind::Scout);
    let beside = cell_center(origin_of(site) + IVec2::new(0, 4));
    world.get_mut::<Transform>(scout).unwrap().translation = beside;
    run(&mut host, 1, &mut mirror, &mut player);
    let shown = mirror.things.get(&id).expect("never shown");
    assert_eq!(shown.team, None);
    assert_eq!(shown.thing, site);
}

fn enter_in(host: &mut WorldHost, color: Option<SideColor>) -> (LocalConnection, Team) {
    let (mut player, world_end) = local_connection();
    host.connect(Box::new(world_end));
    player.send(&Message::EnterWorld {
        version: env!("CARGO_PKG_VERSION").into(),
        protocol: WORLD_PROTOCOL,
        player: PlayerKey::new_random(),
        color,
        nickname: None,
    });
    host.step(SIMULATION_TICK);
    let team = entered(&mut player).expect("the world let the player in");
    (player, team)
}

#[test]
fn players_get_the_colour_they_chose_unless_another_side_has_one_like_it() {
    let mut host = WorldHost::new(29);
    let teal = SideColor([20, 170, 180]);
    let nearly_teal = SideColor([25, 165, 185]);
    let (mut first, first_team) = enter_in(&mut host, Some(teal));
    let (_second, second_team) = enter_in(&mut host, Some(nearly_teal));
    assert_eq!(host.colors[&first_team], teal);
    let given = host.colors[&second_team];
    assert!(
        given.distance(teal) >= ALIKE_COLORS,
        "{given:?} is too like teal"
    );
    for (&team, &color) in &host.colors {
        for (&other, &other_color) in &host.colors {
            assert!(team == other || color.distance(other_color) >= ALIKE_COLORS);
        }
    }

    let mut mirror = WorldMirror::default();
    run(&mut host, 1, &mut mirror, &mut first);
    assert_eq!(mirror.colors.get(&first_team), Some(&teal));
    assert_eq!(mirror.colors.get(&second_team), Some(&given));
}

#[test]
fn a_side_at_the_unit_limit_deploys_no_more_until_it_loses_one() {
    let mut host = WorldHost::new(29);
    let (mut player, mut mirror) = entered_with_mirror(&mut host);
    let team = Team::Azure;
    let world = host.world();
    let barracks = free_site_near_base(world, team, BuildingKind::Barracks);
    let (_, tank_position) = own_unit(world, team, UnitKind::Tank);
    world.resource_scope(|world, mut map: Mut<GameMap>| {
        let mut commands = world.commands();
        spawn_building(
            &mut commands,
            &mut map,
            BuildingKind::Barracks,
            team,
            barracks,
        );
        let mut owned = world
            .query_filtered::<&Team, With<Unit>>()
            .iter(world)
            .filter(|&&owner| owner == team)
            .count();
        let mut commands = world.commands();
        while owned < MOST_UNITS_PER_SIDE {
            spawn_unit(&mut commands, UnitKind::Rifleman, team, tank_position, 0.0);
            owned += 1;
        }
    });
    world.flush();
    let units_of = |host: &mut WorldHost| {
        let world = host.world();
        world
            .query_filtered::<&Team, With<Unit>>()
            .iter(world)
            .filter(|&&owner| owner == team)
            .count()
    };
    player.send(&Message::Orders {
        commands: vec![PlayerCommand::Enqueue {
            item: BuildItem::Unit(UnitKind::Rifleman),
            copies: 1,
        }],
    });
    run(&mut host, 30, &mut mirror, &mut player);
    assert_eq!(units_of(&mut host), MOST_UNITS_PER_SIDE);
    assert!(mirror.told.contains(&SideNews::UnitLimitReached));

    let world = host.world();
    let lost = world
        .query_filtered::<(Entity, &Team), With<Unit>>()
        .iter(world)
        .find(|(_, owner)| **owner == team)
        .map(|(entity, _)| entity)
        .expect("the side has units");
    world.despawn(lost);
    run(&mut host, 1, &mut mirror, &mut player);
    assert_eq!(
        units_of(&mut host),
        MOST_UNITS_PER_SIDE,
        "the waiting unit came out"
    );
}

#[test]
fn a_world_grows_crystal_deposits_away_from_bases_while_few_are_fresh() {
    let mut host = WorldHost::new(29);
    let (mut player, mut mirror) = entered_with_mirror(&mut host);
    for round in 1..=5 {
        host.grow_deposits(round);
    }
    let mining = host.mining_sides();
    assert_eq!(
        host.deposits.len(),
        mining + 1,
        "one more fresh deposit than sides that mine"
    );
    let deposits = host.deposits.clone();
    let recorded: Vec<bool> = deposits
        .iter()
        .map(|&middle| {
            host.mined
                .in_chunk(chunk_of(middle))
                .any(|(cell, _)| cell == middle)
        })
        .collect();
    assert!(
        recorded.iter().all(|&shown| shown),
        "not recorded for players"
    );
    let world = host.world();
    let structures: Vec<Vec3> = world
        .query_filtered::<&Transform, With<Building>>()
        .iter(world)
        .map(|transform| transform.translation)
        .collect();
    let map = world.resource::<GameMap>();
    for &middle in &deposits {
        assert!(
            map.crystal_at(middle) > 0,
            "no crystal at a deposit's middle"
        );
        let nearest = structures
            .iter()
            .map(|&at| (world_to_cell(at) - middle).as_vec2().length())
            .fold(f32::MAX, f32::min);
        assert!(
            nearest > 16.0,
            "a deposit grew {nearest} cells from a structure"
        );
    }
    run(&mut host, 1, &mut mirror, &mut player);
    assert!(mirror.told.contains(&SideNews::CrystalSurfaced));
}

#[test]
fn the_same_world_grows_the_same_deposit_in_the_same_round() {
    let middle = || {
        let mut host = WorldHost::new(41);
        host.grow_deposits(3);
        host.deposits.clone()
    };
    let first = middle();
    assert_eq!(first.len(), 1);
    assert_eq!(first, middle());
}

#[test]
fn a_player_whose_computer_neighbour_fell_gets_another_after_a_while() {
    let mut host = WorldHost::new(29);
    let (_first, _) = enter(&mut host);
    let (_player, team) = enter(&mut host);
    let site = host.sites[&team];
    let neighbour = |host: &WorldHost| {
        host.computer_sides
            .iter()
            .find(|(_, computer)| {
                (**computer - site).as_vec2().length() <= COMPUTER_NEIGHBOUR_REACH
            })
            .map(|(&computer, _)| computer)
    };
    let fallen = neighbour(&host).expect("the newcomer has a computer neighbour");
    let world = host.world();
    let everything: Vec<Entity> = world
        .query::<(Entity, &Team)>()
        .iter(world)
        .filter(|(_, owner)| **owner == fallen)
        .map(|(entity, _)| entity)
        .collect();
    for entity in everything {
        world.despawn(entity);
    }
    for _ in 0..TICKS_BETWEEN_LOOKS_AT_COMPUTER_SIDES + 1 {
        host.step(SIMULATION_TICK);
    }
    assert_eq!(neighbour(&host), None, "the fallen neighbour stayed");
    for _ in 0..TICKS_BETWEEN_COMPUTER_NEIGHBOURS {
        host.step(SIMULATION_TICK);
    }
    assert!(neighbour(&host).is_some(), "no new neighbour came");
}

#[test]
fn a_computer_neighbour_is_as_hard_as_the_player_is_big() {
    let mut host = WorldHost::new(29);
    let (_player, team) = enter(&mut host);
    assert_eq!(host.neighbour_difficulty_for(team), Difficulty::Normal);
    let site = host.site_of(team).unwrap();
    let world = host.world();
    world.resource_scope(|world, mut map: Mut<GameMap>| {
        let mut commands = world.commands();
        for index in 0..STRUCTURES_FOR_A_HARD_NEIGHBOUR as i32 {
            let origin = site + IVec2::new(-20 + index * 3, 12);
            spawn_building(
                &mut commands,
                &mut map,
                BuildingKind::PowerPlant,
                team,
                origin,
            );
        }
    });
    world.flush();
    assert_eq!(host.neighbour_difficulty_for(team), Difficulty::Hard);
}

#[test]
fn entering_again_elsewhere_lets_go_of_the_older_connection() {
    let mut host = WorldHost::new(29);
    let key = PlayerKey::new_random();
    let (mut older, team) = enter_as(&mut host, &key);
    let (mut newer, team_again) = enter_as(&mut host, &key);
    assert_eq!(team_again, team);
    assert!(was_refused(&mut older));
    assert!(!was_refused(&mut newer));
    assert_eq!(host.player_count(), 1);
}

#[test]
fn a_player_whose_side_fell_starts_anew() {
    let mut host = WorldHost::new(29);
    let key = PlayerKey::new_random();
    let (_, team) = enter_as(&mut host, &key);
    let world = host.world();
    let everything: Vec<Entity> = world
        .query::<(Entity, &Team)>()
        .iter(world)
        .filter(|(_, owner)| **owner == team)
        .map(|(entity, _)| entity)
        .collect();
    for entity in everything {
        world.despawn(entity);
    }
    host.step(SIMULATION_TICK);

    let (_, new_team) = enter_as(&mut host, &key);
    assert_ne!(new_team, team);
}

#[test]
fn players_enter_a_world_on_sides_of_their_own_and_command_them() {
    let mut host = WorldHost::new(29);
    let (mut first, first_team) = enter(&mut host);
    let (mut second, second_team) = enter(&mut host);
    assert_eq!(first_team, Team::Azure);
    assert_eq!(second_team, Team::from_index(4));
    let mut second_mirror = WorldMirror::default();
    second.send(&Message::Orders {
        commands: vec![PlayerCommand::Enqueue {
            item: BuildItem::Structure(BuildingKind::TechCenter),
            copies: 1,
        }],
    });
    host.step(SIMULATION_TICK);
    host.step(SIMULATION_TICK);
    follow(&mut second_mirror, &mut second);
    assert!(
        matches!(
            second_mirror.told[..],
            [SideNews::Refused(EnqueueRefusal::Requires(_))]
        ),
        "the newcomer was not told why: {:?}",
        second_mirror.told
    );
    let mut first_mirror = WorldMirror::default();
    follow(&mut first_mirror, &mut first);
    assert!(first_mirror.told.is_empty(), "told another side's news");

    let world = host.world();
    let (tank, id, start) = world
        .query::<(Entity, &Unit, &Team, &SimId, &Transform)>()
        .iter(world)
        .find(|(_, unit, team, ..)| **team == second_team && unit.0 == UnitKind::Tank)
        .map(|(entity, _, _, id, transform)| (entity, *id, transform.translation))
        .expect("the newcomer has a starting tank");
    let goal = rimefront_sim::world::map::world_to_cell(start) + IVec2::new(0, 6);
    second.send(&Message::Orders {
        commands: vec![PlayerCommand::Ground {
            units: vec![id],
            goal,
            order: GroundOrder::Move,
            queued: false,
            refinery: None,
            together: false,
        }],
    });
    for _ in 0..100 {
        host.step(SIMULATION_TICK);
    }
    let moved = host.world().get::<Transform>(tank).unwrap().translation;
    assert!(moved.distance(start) > 3.0, "the tank stayed at {start}");
}

fn answer_to(host: &mut WorldHost, version: &str, protocol: u32) -> Option<Message> {
    let (mut player, world_end) = local_connection();
    host.connect(Box::new(world_end));
    player.send(&Message::EnterWorld {
        version: version.into(),
        protocol,
        player: PlayerKey::new_random(),
        color: None,
        nickname: None,
    });
    host.step(SIMULATION_TICK);
    player
        .drain()
        .into_iter()
        .find_map(|arrival| match arrival {
            Arrival::Message(message @ (Message::Entered { .. } | Message::Refused { .. })) => {
                Some(message)
            }
            _ => None,
        })
}

#[test]
fn a_game_of_another_protocol_is_turned_away_and_one_of_another_version_is_not() {
    let mut host = WorldHost::new(29);
    let refusal = |answer: Option<Message>| match answer {
        Some(Message::Refused { reason }) => reason,
        other => panic!("not refused: {other:?}"),
    };
    let older_game = refusal(answer_to(&mut host, "0.0.1", 0));
    assert!(older_game.contains("update the game"), "{older_game}");
    let newer_game = refusal(answer_to(&mut host, "99.0.0", WORLD_PROTOCOL + 1));
    assert!(newer_game.contains("server needs updating"), "{newer_game}");
    let same_protocol = answer_to(&mut host, "99.0.0", WORLD_PROTOCOL);
    assert!(matches!(same_protocol, Some(Message::Entered { .. })));
}

#[test]
fn a_player_who_leaves_is_let_go() {
    let mut host = WorldHost::new(29);
    let (player, _) = enter(&mut host);
    drop(player);
    host.step(SIMULATION_TICK);
    assert_eq!(host.player_count(), 0);
}
