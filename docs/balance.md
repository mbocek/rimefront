# Balance

```sh
make balance              # 12 AI matches per pairing, about a minute on 10 cores
make balance MATCHES=40   # tighter numbers
cargo run --release --bin balance -- --matches 40 --personalities   # each commander personality against Balanced
```

`src/bin/balance.rs` runs the headless simulation (`rimefront::headless`) in parallel and prints a Markdown report:

- **Equal-cost duels:** $3000 of one unit type attack-moves into $3000 of another, on both sides of the river.
  The score is the row's remaining army value minus the column's (+100 = the row wins untouched).
- **AI against AI:** the computer plays the Coalition side too. With fog of war, Normal plays a mirror, then
  Hard and Easy challenge Normal, Hard challenges Easy and itself, and Brutal challenges Hard; a last mirror without fog shows what scouting changes. Sides alternate every
  match, so a favoured base site shows up in its own column.
- **Unit ledger:** how many of each unit the AIs built and lost, and the damage they dealt per credit spent.

Results after tuning (40 matches per pairing; the simulation is deterministic, so each pair of matches is played
on its own map variant, once from each corner):

| Duel ($3000 a side) | Rifleman | Rocketeer | Grenadier | Sniper | Scout Buggy | Raider Bike | Battle Tank | Stealth Tank | Bulwark | Howitzer | Gunship | Bomber | Fighter | Flak Track | Flame Trooper | Missile Truck |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **Rifleman** | 0 | +83 | −85 | +42 | −79 | +76 | −50 | +63 | −16 | −91 | +80 | +30 | +100 | −16 | −10 | −90 |
| **Rocketeer** | −83 | 0 | −88 | −99 | −12 | +85 | +68 | +75 | +59 | −79 | +92 | +54 | +100 | +60 | −78 | −47 |
| **Grenadier** | +85 | +88 | −9 | −100 | −57 | +74 | −66 | −32 | −66 | −81 | −100 | −100 | 0 | −59 | +90 | −80 |
| **Sniper** | −42 | +99 | +100 | 0 | −98 | −95 | −97 | −96 | −97 | −98 | −100 | −100 | 0 | −96 | +23 | −97 |
| **Scout Buggy** | +79 | +12 | +57 | +98 | 0 | −10 | −49 | +32 | −58 | +26 | +83 | +70 | +100 | +80 | +89 | +32 |
| **Raider Bike** | −76 | −85 | −74 | +95 | +10 | 0 | −45 | +50 | −28 | +33 | +42 | −24 | +100 | +82 | −61 | +42 |
| **Battle Tank** | +50 | −68 | +66 | +97 | +49 | +45 | 0 | +64 | −12 | +62 | −100 | −100 | 0 | +87 | +79 | +68 |
| **Stealth Tank** | −63 | −75 | +32 | +96 | −32 | −50 | −64 | 0 | −67 | +48 | 0 | +8 | +100 | +75 | +21 | +41 |
| **Bulwark** | +16 | −59 | +66 | +97 | +57 | +28 | +12 | +67 | 0 | +70 | −100 | −100 | 0 | +86 | +81 | +70 |
| **Howitzer** | +91 | +79 | +81 | +98 | −26 | −33 | −62 | −48 | −70 | 0 | −100 | −100 | 0 | +11 | +88 | +14 |
| **Gunship** | −80 | −92 | +100 | +100 | −83 | −42 | +100 | 0 | +100 | +100 | 0 | +100 | −89 | −89 | +100 | +100 |
| **Bomber** | −30 | −54 | +100 | +100 | −70 | +24 | +100 | −8 | +100 | +100 | −100 | 0 | −100 | −52 | +100 | +100 |
| **Fighter** | −100 | −100 | 0 | 0 | −100 | −100 | 0 | −100 | 0 | 0 | +89 | +100 | 0 | −100 | 0 | 0 |
| **Flak Track** | +16 | −60 | +59 | +96 | −80 | −82 | −87 | −75 | −86 | −11 | +89 | +52 | +100 | 0 | +80 | −45 |
| **Flame Trooper** | +10 | +78 | −90 | −23 | −90 | +61 | −79 | −21 | −81 | −88 | −100 | −100 | 0 | −80 | 0 | −93 |
| **Missile Truck** | +90 | +47 | +80 | +97 | −32 | −42 | −68 | −41 | −70 | −14 | −100 | −100 | 0 | +45 | +93 | 0 |

| Challenger | vs defender | fog | wins | losses | unfinished | median length | SW : NE site wins |
|---|---|---|---|---|---|---|---|
| Normal | Normal | on | 18 | 17 | 5 | 7.4 min | 18 : 17 |
| Hard | Normal | on | 29 | 6 | 5 | 7.1 min | 21 : 14 |
| Normal | Hard | on | 5 | 33 | 2 | 7.7 min | 19 : 19 |
| Easy | Normal | on | 5 | 34 | 1 | 8.4 min | 18 : 21 |
| Brutal | Hard | on | 34 | 4 | 2 | 8.6 min | 21 : 17 |
| Normal | Normal | off | 13 | 26 | 1 | 4.6 min | 22 : 17 |

The challenger plays the Coalition and the defender the Syndicate. The defender wins the Normal mirror more
often, but it does the same with both sides on one faction or with the factions swapped, so that is the
computer playing the player's team (which a person does in a real battle), not the factions. The south-west
corner used to win more often (181:102 with fog and 190:101 without, in 300-match runs) because the rules were
not mirror images: a new unit with no rally point stepped east out of its factory, towards the middle for the
south-west base and towards the map's edge for the north-east one, and was spawned facing east; a point on the
edge between two cells (the middle of an even structure, which is what attack orders aim at) always fell in
the cell to its south-west; engineers walked to a structure's south-west corner; and a route starting on the
mirror diagonal was planned without mirroring. With every die rolled to the middle of its range, a match from
opposite corners now plays in exact mirror image until the armies meet, where float rounding takes over
(found by checking it second by second), and in 300-match runs the corners win 147:132 with fog and 142:151
without. A commander that picks a
vehicle it cannot afford yet saves for it instead of choosing again, so the heavy units of the Tech Center
(Bulwark, Missile Truck, Howitzer, Gunship) now appear in a long match. Every unit has a counter: riflemen beat rocketeers, flame troopers burn any infantry but melt before
vehicles, scouts hunt infantry, rocketeers kill armour, tanks and the Bulwark beat light vehicles, and howitzers
and missile trucks shell infantry but lose to anything fast that reaches them. Unfinished matches are mostly
mutual exhaustion: both sides out of units, money and harvesters, with only turrets left standing. Hard used to
think every 0.6 s and lost to Normal because of it; it thinks as often as Normal and wins on 30 % more income and
a first wave of eight instead of six. Brutal, the level above it, has 60 % more income, a first wave of nine and
waves that grow by three units instead of two. The new Grenadier beats infantry and loses to every vehicle, the
Raider Bike hunts artillery and loses to infantry, and the Stealth Tank loses a stand-up fight to the Battle Tank:
it is meant to fire first from hiding, which equal-cost duels do not show. The Fighter only shoots aircraft, so
against ground units its duels end even; the computer builds it only once it has seen enemy aircraft. Units now also prefer targets that can
hurt them (a tank picks the rocketeer before the rifleman next to it), which made matches shorter and left fewer
unfinished.

## Antiquity

`cargo run --release --bin balance -- --era antiquity` runs the same report for the ancient army (see
[eras.md](eras.md)): the duels take every armed fighting unit of the age. The ancient lines form a circle: spears
stop horsemen (+59) and chariots (+64), horsemen ride down archers (+71) and catapults, archers shoot spearmen
(+38), chariots beat archers (+29) and catapults (+47), and catapults crush massed infantry (+25 against
spearmen, +84 against archers). With 96 matches per pairing Hard beats Normal 76:18 and 81:15 (as challenger and
as defender), Brutal beats Hard 76:19, Easy wins 1 of 96 against Normal; a match takes 8-11 minutes.

The war elephant and the scorpion crew, both behind the Temple of Learning, sit across that circle: the
elephant tramples archers (+68), horsemen (+48) and catapults (+60) and loses to spearmen (-24), chariots
(-18) and above all scorpion crews (-76); the scorpion crew pierces elephants and chariots (+57) and is
overrun by spearmen (-73), archers (-71) and horsemen (-38). Over a tournament the computer's scorpion crews
deal 2.36 damage per credit, its elephants 0.84. With them, 96 matches per pairing: Hard beats Normal 80:16 and
84:11, Brutal beats Hard 82:13, Easy against Normal 35:53, matches of Normal and Easy taking 15 minutes. The
same tournament without them, on the commit before, came out 80:16, 83:12, 76:19 and 34:55, so the new units
leave the order of the difficulties as it was; Easy's 1 win of 96 above predates the gentler Normal.

### Attack waves before the modern age

Hard differs from Normal by 30 % more income and a first wave of eight instead of six. Measured apart, 96
matches each against Normal: the income alone wins in every age (73:22 in the industrial one), but the bigger
waves alone won only in the modern age (75:15) and the future (61:23); they lost in antiquity (19:48) and the
industrial age (24:67) and came out even with gunpowder (47:42). Easy's small waves of four beat Normal 63:29
in the age of gunpowder. So before the modern age every difficulty attacks with Normal's waves and differs only
in income and how often it thinks (`Difficulty::attacking_in`), except Easy in antiquity, where its small waves
are what keeps it below Normal (with Normal's waves it held Normal 49:43). The modern age and the future keep
their waves, so modern battles are unchanged. Two lessons from it: a pairing of 24 matches swung a mirror match
from 9:11 to 19:5 between ages, so difficulty orders are now judged on 96, and the industrial "out of order"
found on 24 was real at 96 (Hard against Normal 40:51 and 42:50).

### Hills

The report plays on gentle land. The same pairings on hilly maps, 80 matches each with fog, wins of the first
side : wins of the second (gentle land in brackets): Hard against Easy 67:11 (70:7), Hard against Normal 31:45
(41:37), Easy against Normal 50:22 (49:22), Brutal against Hard 59:9 (71:6). Neither corner is
favoured. Damage per credit moves little: Grenadiers 2.44 (2.00), Battle Tanks 2.64 (2.39), Howitzers 1.63
(1.57), Gunships 0.69 (0.77).

### A gentler Normal

Normal is meant to be the difficulty a player still learning the game can beat. Easy and Normal (Hard and
Brutal are unchanged):

- leave the other sides alone at the start, Normal for 3 minutes and Easy for 4, and wait at least 75 s
  (Easy 120 s) between waves (`Difficulty::first_attack_after_secs`, `secs_between_waves`);
- send a wave of the size they planned and gather at most two more units at home (Easy one), so the quiet
  time does not end in one big wave (`army_at_home_limit`);
- grow their waves by one unit each instead of two, and earn 70 % (Easy 55 %) of the income.

Head-to-head pairings of AI commanders reward waiting: the side that attacks later defends with turrets at
home and wins, so Easy beat Normal there. What a player meets is better measured by one challenger against
each difficulty, so the tournament also plays Hard against Easy and against Hard. Hard's wins in 48 matches
with fog, against Easy / Normal / Hard: antiquity 35 / 30 / 21, gunpowder 48 / 39 / 21, industrial 41 / 31 /
23, modern 39 / 39 / 18, future 34 / 23 / 24. In the future Hard's early waves break on Normal's laser
turrets and Normal holds it as well as another Hard does. A player who only sits in the base
(`tests/personalities.rs`) is now beaten sooner, in about 4.5 minutes instead of 8, because the first wave
comes later with tanks in it instead of the opening riflemen; a player who builds in the quiet three minutes
meets it with a base. Thinking every 1.5 s instead of 1 s was tried and dropped: it lost several maps in 2.5
minutes.

## The age of gunpowder

`--era gunpowder`, 24 matches per pairing: musketeers stop cuirassiers (+58), cuirassiers ride down bombardiers
(+18), dragoons (+38) and field guns (+43), bombardiers scatter musketeers (+53), and field guns shell musketeers
(+50) and bombardiers (+73). The dragoon is the weakest in a stand-up fight, as the scout is in the modern age;
it is fast and beats bombardiers. With 96 matches per pairing and Normal's waves for every difficulty, Hard
beats Normal 74:22 and 69:25 (as challenger and as defender), Brutal beats Hard 71:22 and Easy wins 4 of 96
against Normal; with its own early waves of four Easy had held Normal 12:11. A match takes 7-9 minutes.

The war wagon and the jaeger stand behind the Academy. The wagon beats musketeers (+68), bombardiers (+78) and
jaegers (+95) and loses to cuirassiers (-47), its own field guns' fire (-23 against them) and evenly to
dragoons (-7); its gun is made for men, not for horses or gun carriages. The jaeger, like the sniper, loses an
open fight to the line infantry (-34) and beats bombardiers (+56), and any rider runs it down. With them, 96
matches per pairing: Hard beats Normal 87:6 and 88:8, Brutal beats Hard 69:24, Easy against Normal 28:63, as
on the commit before (88:6, 87:8, 71:22, 27:66). Normal mirrors are left unfinished more often, 22 of 96
against 14 before: a wagon holding a base against foot soldiers stalls waves that bring no cavalry.

## The industrial age

`--era industrial`, 24 matches per pairing: fusiliers beat landships in numbers (+63) and lose to mortars and
armoured cars, mortars break fusiliers (+68), the armoured car hunts infantry and mortars (+46, +65), the
landship beats cars, mortars and siege guns, and the siege gun shells everything on the ground but the
landship. Biplanes only fight aircraft; the bomber is the counter to the landship and siege gun and loses to
biplanes and flak. With Normal's waves for every difficulty (see above), 96 matches per pairing: Hard beats
Normal 73:22 and 69:25, Brutal beats Hard 72:19, Easy wins 8 of 96 against Normal. With their own waves Hard
had come out even with Normal (40:51, 42:50) and Brutal with Hard (45:47).

The ironclad and the airship stand behind the Laboratory. The ironclad beats landships (+29), siege guns (+44),
armoured cars (+85) and mortars (+66) and, like the landship, loses to massed fusiliers (-65) and to bombers;
the airship bombs every ground unit but the fusilier (-22, even with armoured cars at +11) and falls to
biplanes. With them, 96 matches per pairing: Hard beats Normal 61:25 and 70:25, Brutal beats Hard 73:18, as on
the commit before (62:26, 70:25, 72:19). Easy against Normal came out 77:11, and 77:8 on the commit before:
in the industrial age Easy now beats Normal, with or without the new units, which the numbers above predate
and which is still open.

## The future

`--era future`, 24 matches per pairing: exo troopers beat lancers (+89), lancers beat hover tanks (+38) and rail
cannons (+27), hover bikes beat troopers (+74), lancers and rail cannons, the hover tank beats troopers, bikes and
rail cannons, and the rail cannon shells troopers (+57). The interceptor only fights aircraft.

Four units join it. The juggernaut, behind the Tech Center, beats hover tanks (+26), rail cannons (+85) and bikes
(+78) and loses to troopers (-64) and lancers (-69): its rail guns do 30 % against soldiers. The strike drone
hunts every vehicle (+100 against hover tanks and juggernauts) and falls to troopers (-85), lancers (-60),
interceptors (-69) and sentinels (-86). The phantom hides when it keeps still and, like the stealth tank, loses
a stand-up fight to the main tank (-82). The sentinel, from the Factory without a Tech Center, shoots down
drones (+86) and interceptors and is nearly harmless on the ground.

With 96 matches per pairing Hard loses to Normal 24:59 and, challenged by Normal, 22:63; Brutal beats Hard
59:30 and Easy beats Normal 57:8 with 31 unfinished. The commit before the four units played the same (24:59,
22:63, 59:29, 57:8): the order was broken before them and is still open. The 61:21, 69:13 and 19 of 96 measured
when the future was added came before the AI changes above.

## Commander personalities

Each personality plays Normal against the Balanced commander on Normal, with fog of war, 40 matches per
pairing on alternating sides and maps (`--personalities`, a few seconds):

| Challenger | vs defender | fog | wins | losses | unfinished | median length | SW : NE site wins |
|---|---|---|---|---|---|---|---|
| Normal Rusher | Normal Balanced | on | 14 | 26 | 0 | 7.2 min | 24 : 16 |
| Normal Fortress | Normal Balanced | on | 27 | 8 | 5 | 5.3 min | 19 : 16 |
| Normal Armoured | Normal Balanced | on | 20 | 14 | 6 | 7.2 min | 18 : 16 |
| Normal AirPower | Normal Balanced | on | 21 | 13 | 6 | 7.4 min | 18 : 16 |

Over 200 matches per pairing the Fortress wins 106:64, as its guns stop the early waves, the Armoured commander
112:73 and the Air power commander 100:85; the Rusher loses 79:119, as its early waves break on turrets. The Air
power commander lost three in five while the corners were unequal (see above), not because of its Helipads. Tuning that was measured and kept: the Armoured commander builds its first
Gun Turret right after the War Factory and no bigger first wave (it lost 6:12 before), and the Air power
commander builds its second Refinery before the Tech Center (14:26 before). A second early Gun Turret and no
penalty on tanks for the Air power commander did worse (12:27).

## Tried and rejected

Measured with the computer's change on one side only, against the unchanged commander on the other (40 matches per
pairing, Normal against Normal), so both sides of the result count:

- **Attack waves at one pace.** Holding a wave to its slowest unit won 31:7 and 31:9 without fog of war, but with
  fog, where nearly every game is played, it lost 11:26 and 16:19 (unchanged: about 15:22); a wave held to its
  median speed did worse (8:29). Waves still travel at each unit's own speed; only the player's group orders
  keep a pace.
- **Stealth Tanks kept in ambush.** Two Stealth Tanks lying still on the approach to the base changed nothing
  (22 against 23 wins for the side that builds them) and their damage per credit fell from 0.77 to 0.49, as they
  rarely met anyone.
- **Waves timed by the rain.** Setting off with three quarters of a wave while it rains, and holding a full wave
  for rain due within 45 s, changed no result (17:23 either way). After the first wave the computer sends each
  new unit to the front as it is built, so in rain it has 0-2 units waiting at home, and the first wave leaves
  before the first rain (4.5 minutes at the earliest on the test maps).
- **Gathering the army.** Once the enemy army has not been seen for 90 s the computer sends whatever waits at
  home, so most launches are trickles (839 against 649 full waves over a tournament, 515 of them a single unit).
  Waiting for half a wave (14:25 and 18:22 against about 17:23 unchanged) or for a full one (15:25, 18:22) made
  no difference, so trickling is not what decides these matches, and it is no foothold for the ideas above.
