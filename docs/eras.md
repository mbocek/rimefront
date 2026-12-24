# Ages

A battle is fought in one age. Every side builds that age's army and that age's defences; the other structures
are the same buildings in every age, only in its look and under its name (`BuildingKind::name_in`: an ox mill,
windmill, coal power station, power plant or fusion reactor all give power). Briefings and objectives say
"headquarters" for whatever the age calls its Command Center. The game knows five ages, antiquity, gunpowder, the
industrial age, the modern age and the future, and has an army for every one: antiquity, the age of gunpowder,
the industrial age, the modern age and the future, a world's final age. The *Age* setting of the quick battle, the mission generator, the random battle and the battle editor picks one (the first three can also roll it, from dice of its own so the map stays). Each campaign goes through the ages in order (see [levels.md](levels.md)).

The ages come from a plan for a persistent world that goes through them towards a final race; what was
decided is recorded below and in [persistent-world.md](persistent-world.md).

## Lines

Each unit belongs to a line, its place in an army whatever the age (`UnitLine` in `crates/sim/src/sim/eras.rs`),
and each line has at most one unit per age. Defences have lines too (`DefenceLine`): tower, anti-aircraft gun,
bunker and wall.

| Line | Antiquity | Gunpowder | Industrial | Modern | Future |
| --- | --- | --- | --- | --- | --- |
| Infantry | Spearman | Musketeer | Fusilier | Rifleman | Exo Trooper |
| Anti-armour | Scorpion Crew (Tech Center) | - | - | Rocketeer | - |
| Ranged | Archer | Bombardier | Mortar Team | Grenadier | Lancer |
| Healer | Healer | Field Surgeon | Orderly | Field Medic | Medtech |
| Builder | Builder | Sapper | Pioneer | Engineer | Fabricator |
| Fast | Horseman | Dragoon | Armoured Car | Scout Buggy | Hover Bike |
| Marksman | - | Jaeger (Tech Center) | - | Sniper (Coalition) | - |
| Main | Chariot | Cuirassier | Landship | Battle Tank | Hover Tank |
| Heavy | War Elephant (Tech Center) | War Wagon (Tech Center) | Ironclad (Tech Center) | Bulwark (Coalition, Tech Center) | Juggernaut (Tech Center) |
| Stealth | - | - | - | Stealth Tank (Tech Center) | Phantom (Tech Center) |
| Mobile anti-aircraft | - | - | - | Flak Track | Sentinel |
| Siege | Catapult (Tech Center) | Field Gun (Tech Center) | Siege Gun (Tech Center) | Howitzer | Rail Cannon (Tech Center) |
| Transport | Supply Wagon | - | Lorry | Troop Carrier | Hover Carrier |
| Harvester | Ore Cart | Ore Wagon | Steam Harvester | Harvester | Harvest Drone |
| Gunship | - | - | Airship (Tech Center) | Gunship (Tech Center) | Strike Drone (Tech Center) |
| Fighter | - | - | Biplane | Fighter | Interceptor |
| Bomber | - | - | Biplane Bomber | Bomber | - |
| Tower | Watchtower | Cannon Tower | Pillbox | Gun Turret | Laser Turret |
| Anti-aircraft | - | - | Flak Cannon | Flak Cannon | Flak Cannon |
| Wall | Palisade | Palisade | Wall | Wall | Wall |

Horses and oxen trot in a unit's `Drive` loop, the diagonal pairs of legs together, each leg its own node
swung at the shoulder or hip (`mounts.py`). Nothing before the industrial age explodes: a horse, cart, catapult
or field gun falls in a cloud of dust with a thud and splintering timber, and lies on its side in its side's
colours instead of a burnt-out hull (`UnitKind::burns_when_destroyed`, `BlastSize::DustCloud`, `Sound::WreckFall`). For the same
reason only structures and machines smoke and burn as they are damaged; soldiers and animals do not.

The future's hover craft run as wheeled vehicles do. The **Project** (12 000 credits, 10 minutes to build,
20 000 health, 200 power, Tech Center first) stands only in the future and only in a persistent world: it is what
the world's final age races for. It guards itself against ground and air (`PROJECT_GUARD`, range 15), so a raid
cannot take it while its side sleeps: alone it beats off six hover bikes with two gunships, twelve hover tanks
(12 000 credits), seven juggernauts (11 200) or nine or fourteen strike drones, but twenty hover tanks bring it
down in a minute, twelve juggernauts in under three and six rail cannons, outranging it, in about four
(`tests/eras.rs`, probes on 2026-11-28 and, for juggernauts and drones, 2026-12-19). The juggernaut's rail guns
are made to crack armour and do a third of their damage to structures; at full damage seven of them took the
Project in under a minute.

A line with no member in an age keeps what it has: a supply wagon stays a supply wagon through the age of
gunpowder and becomes a troop carrier in the modern one, and the palisade stands in both early ages
(`Eras::Span`).

The other modern lines, flame, raiders, stealth tanks, rocket artillery, mobile anti-aircraft,
and repair, have no member before the modern age: an earlier army has none of them, and nothing
earlier becomes one. A unit whose line skips an age is promoted into the next age that has a member: a
scorpion crew stays one through the ages of gunpowder and industry and becomes a rocketeer in the modern one. The industrial age takes to the air: the Helipad stands from it on, and
the Flak Cannon and the Wall stand in it and the modern age; the Rocket Bunker only in the modern one. Aircraft
are known by their line (`lands_on_pad`, `rearms_at_pad`), so biplanes land and rearm as jets do, and a
model's `Propeller` node spins about the length of the plane where a `Rotor` spins upright. The airship is the
industrial age's gunship: it hangs over its target like a helicopter, drops bombs and sees 20 m, and its
pusher propeller spins as a biplane's does. The ironclad, the age's heavy unit, is a riveted tank with a
turret that beats landships. Both factions field the same army in the early ages.

In the age of gunpowder a line of muskets stops heavy cavalry, the cuirassier rides down bombardiers and field
guns, bombardiers scatter musketeers, and field guns shell any massed infantry. Cuirassiers charge at arm's
length like spearmen and horsemen. Behind the Academy, the war wagon, a rolling fort with a gun, scatters
anything on foot and falls to cuirassiers, dragoons and field guns, whose shot its planks do not stop; the
jaeger hides like a sniper when it keeps still, picks off bombardiers from 15 m and is ridden down by any
rider.

The war elephant is antiquity's heavy unit: it tramples archers, riders and chariots and breaks palisades, and
falls to a wall of spears or to scorpion crews, whose bolts pierce anything that is not on foot. Both need the
Temple of Learning.

Spearmen and horsemen fight at arm's length: they charge whatever comes within ten metres beyond their reach,
where gunmen look only six beyond theirs (`CHARGE_BEYOND_REACH` in `combat.rs`), so they do not stand under
arrows from just out of reach. Spears hurt horses more than men; the sabre the other way round.

A computer side does not split a wave that is mostly fighters hand to hand to send half of it round the flank:
foot soldiers on the long way arrive too late and both halves are beaten one after the other. With split waves
the Hard commander lost to Normal 7:14 in antiquity; with whole ones it wins 14:6. The numbers of the ancient
army are in [balance.md](balance.md#antiquity).

A mission's lists of allowed units and structures name lines: a level that allows the Rifleman and the Wall
allows the Spearman and the Palisade when it is ancient. A force's starting units and structures are deployed
as their line's member in the level's age, and left out when the line has none.

## When the age turns

The age is the level's (`LevelDefinition::era`); when it changes, `promotion::turn_the_age`:

- refunds, in full, everything queued for the old age and a finished structure of it waiting to be placed,
- forbids the old age's items and allows the new one's,
- spares every structure from damage for ten minutes (`CALM_AFTER_THE_AGE_TURNS_SECS`), so every side has
  time to promote; engineers can still capture,
- tells every side.

Structures that every age builds take on the new look at once. Old units and defences stay as they are, with
their old weapons, until promoted.

**Promotion.** *Promote into the new age* (key B) queues a promotion for each selected unit and defence that
has a successor. A promotion costs 40 % of the successor's price and takes half its build time
(`PROMOTION_PRICE_SHARE`, `PROMOTION_TIME_SHARE` in `production.rs`). A unit is promoted in the production lane
of its successor, so it takes the place of a new unit there, and only when it stands within 12 cells of a
structure that builds the successor when the order is given; a defence is rebuilt where it stands, in the
structures lane. The unit keeps its identity, place, orders and share of health, and its rank: its experience
is scaled by the two prices, so it is as far from the next rank as before, and a veteran's extra health carries
over. A promotion whose unit or defence has fallen or changed hands is dropped and refunded when it reaches the
front of its lane, and so is a defence that is being sold when its rebuilding is done.
A save or a saved world refunds queued promotions when it is loaded, because the simulation
ids they name are handed out afresh then.

When the age turns, `redress_promoted` (`src/view/dressing.rs`) gives a promoted unit or defence the model of
its new kind and links its turret, animations and wall runs again. `RIMEFRONT_CAPTURE_AGE=Modern` turns a
captured battle to that age two seconds in and promotes everything the player owns.

Computer sides promote too, every five seconds: defences first, then their dearest units near home, while they
keep 500 credits for new units and have at most two promotions waiting in a lane.

Nothing in a skirmish turns the age; a persistent world does, on a schedule.

## Ages of a world

A world goes through the ages on a schedule (`AgeSchedule` in `eras.rs`, `LevelDefinition::ages`): it starts
in the first age, and each age lasts at least `--era-days` and turns at the next `--era-hour` of the world's day
after that. A world's day is counted from its first tick, not by the server's clock, and stands still while the
server is down, so the hour drifts from the wall clock; the countdown in the game is what players go by. Only
ages with an army count, and the last of them lasts for good; the final age and how a world ends come with the
future's army. The schedule holds the age the world is in and the tick it began (`age`, `since`) and walks on
from there, so an age given an army in a later release is taken up at the next turn and never puts a world
back. It is worked out from the world's tick, never its `f32` clock, which stops advancing after twelve days of
world time; the seasons of a world are counted from the tick too now. A world grown by the server takes the
flags ([server.md](server.md)); a world the game runs alone has the defaults, a week an age from antiquity,
turning at the twentieth hour. A world saved before it had ages stays in the modern age without a schedule.

The world sends its schedule to every player as they enter (`Message::Entered`), and the game works the age out
from the world's tick as it does the season: the build menu, the models and the countdown below the objective
(the next age and the time left, in yellow in the last day) follow it, while the world alone turns the age and
refunds what was queued.

When the age turns:

- **A side that arrived late in the age** (in its last quarter, `LATE_IN_AN_AGE` in `world_host/promotion.rs`) has
  everything it owns at the turn promoted for free, wherever it stands, and is told how much.
- **The side of a player who is away** is promoted as far as its credits go, in the order computer sides use
  (defences, then the dearest units), wherever its units stand, without keeping anything back and never into
  debt. The player is told on return what was promoted and what was too dear (`SideNews::PromotedWithTheAge`);
  that tally is not saved, so after a restart they are not told.
- **The level's own side, while no player has taken it,** is promoted for free, so its first player starts in
  the age like any newcomer.
- Players present promote their sides themselves during the calm; computer sides as above. Nobody is told of
  a promotion that promoted nothing.

Measured with `rimefront-world-soak --days 1 --era-hours 2 --chance 4242` (20 players coming and going, Apple
M5 Pro, release build), the age turning at hour 20 promoted every side at once without a slow tick:

| World hour | Age | Tick, average | Tick, slowest | Units | Structures |
| --- | --- | --- | --- | --- | --- |
| 19-20 | antiquity | 2.31 ms | 22.4 ms | 284 | 280 |
| 20-21 (turns) | modern | 1.93 ms | 9.6 ms | 243 | 191 |
| 21-22 | modern | 1.44 ms | 20.3 ms | 236 | 185 |

The first nine hours of antiquity took 0.39-0.78 ms a tick, as modern worlds did; the slower hours after them
came with more sides and a wider world, not with the age. The soak writes the age into its last column.

## The finale

The future is a world's final age, its finale. It lasts at least `--finale-days` and is the only age a
**Project** can be built in. A side whose Project stands twelve hours (`PROJECT_HELD_TO_WIN` in
`world_host/finale.rs`) wins the world, together with the allies it has then; whoever left the alliance before has no
share in it. When the finale runs out without a winner, the side whose Project stood longest wins, and when no
Project was ever finished, the one whose Project came furthest in its build queue. Second and third place are
decided the same way, a camp of allies counting its best member; sides that never built anything of a Project
have no place. Projects are looked at every second, so two that stood equally long tie, and the lower side number
goes first. A Project counts only while its side's player is there: a sheltered side cannot be attacked, so
its Project does not stand against anyone while it rests.

Alliances are bounded: one may hold a third of the players who were in the world during the last week, and
never fewer than two. Once the finale begins no new alliance is formed (`SideNews::AlliancesClosed`), though
anyone may still leave one.

When a world ends, its places go into `hall_of_fame.json` beside its save (`net::hall_of_fame`): the world's
seed, when it ended, and for each place the colours and nicknames of its sides ("Player N" without one). Every
player is told who won and let go, and a new world grows in the same directory from the next seed, in the first
age of the same schedule; entering again takes them there.

A resumed world starts in the age of its saved tick without turning it again, with what was left of the calm
(the tick it turned on is saved), and the sides due a free promotion are saved too (layout 8, see
[compatibility.md](compatibility.md)).


## Looks

Units have their own models; scripted reinforcements arrive as their line's member in the level's age. A structure every age builds is shown as `ERA_LOOKS` in `src/view/assets.rs` says,
its modern model otherwise; when the age turns, `redress_buildings_for_the_age` swaps the models of the
structures standing. The ancient models are built by `tools/blender/rimefront_models/antiquity.py`, those of the age of gunpowder by
`gunpowder.py`, `industrial.py` and `future.py` beside it.

A weapon's `look` (`ShotLook` in `crates/sim/src/sim/catalog/weapons.rs`) decides what a shot looks like in flight
and where it lands, and what that sounds like; what it hits and when stay with its `ProjectileStyle`, so
looks change nothing in a battle's results (rail slugs and lances are only drawn flying straight).

| Age | Shots | Where they land | Fallen units and structures |
| --- | --- | --- | --- |
| Antiquity | arrows, thrown stones; a blow shows none | a puff of dust; a stone throws up dust and rocks, no fire | soldiers fall in dust with a cry and a clatter of wood and iron; animals and carts fall; structures collapse in dust and timber, and smoke but never burn when damaged |
| Gunpowder | musket balls unseen, with a flash and white powder smoke at the muzzle; shells | dust for a ball, a blast for a shell | as in antiquity |
| Industrial | tracers, shells, bombs | sparks, blasts | soldiers fall with their rifle and webbing rattling; machines and structures burn |
| Modern | tracers, shells, rockets, flame, bombs | sparks, blasts | as in the industrial age |
| Future | pulse bolts, laser beams standing for a moment, straight glowing rail slugs and energy lances | crackling energy, a blue-white burst for a slug or a lance | exo-troopers fall with failing servos; machines and structures burn |

The barrage support power throws stones in antiquity, cannonballs in the age of gunpowder and rail slugs in
the future, each with its own sound; a mine throws up earth and stones in antiquity and goes off as a charged
cell in the future. Every age moves with its
own noise (`src/audio/battle_noise.rs`): boots, hooves and creaking carts until the industrial age, then
engines, propeller engines for biplanes, rotors and jets, and a hum of hover drives for the future's
floating machines. Riders, drivers and gun crews before the industrial age answer orders as cavalry
("Charge!") rather than as armour crews. Every age plays the battle theme's motif in its own instruments
(see [audio.md](audio.md)).

`tests/era_looks.rs` holds the table of what each age may shoot, sound and move like: a new unit or weapon
that breaks it, an arrow that explodes or a horse with an engine, fails there. `tests/era_roles.rs` checks
that every line works in every age it has a member in: healers heal, builders capture and repair,
transports carry, harvesters earn, each age's anti-air brings down its aircraft, every line is promoted into
the next age, and the computer of every difficulty builds up and attacks in every age.

## What changed for compatibility

The new unit kinds, structures, sounds, projectile styles and commands changed the world protocol to 9 (see
[compatibility.md](compatibility.md)); shots that carry their look instead of their projectile style, and
the blasts and sounds of the ages, changed it to 10. Replays keep the codes of the older shots, so replays
recorded before still play their shells, rockets, arrows and stones. They were added at the end of their lists, so replays and saves of
modern battles read as before, and modern battles play exactly as before (`tests/fingerprints.txt` is
unchanged).
