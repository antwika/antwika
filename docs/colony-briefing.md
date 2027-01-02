# Colony briefing

What a colony iteration reads first: the colony as it stands, the last
scored run, and where things live. One page; each iteration updates it.
The full history is in `docs/decisions.md` and `docs/colony-scorecard.md`.

## The last scored run

- **Run:** "Iteration 175 (a tile several head for is the first's)",
  D-449 to D-451, on seeds 1 to 3 to one hour (`n1` to `n3`; baseline
  `h1` to `h3`, iteration 174's).
- **To 108,000 ticks:** mean mood over the run 857/789/798 (base
  825/798/774), lowest on average 452/-81/183 (220/101/75), tiles mined
  1,305/1,496/1,392, rooms 19/26/30; seed 2 lost a dwarf (a cask carrier
  frozen a step from a deep pool, open problem 1).
- **What iterations 170 to 175 changed:** the architect drafts with its
  role's bonus and `draft_eager` more (D-444, D-446); blood and clutter
  seen every eighth tick (D-445); a raw mushroom's harm below a cut
  (D-448); a tile several dwarves head for is the first's by slot
  (D-449): read as neither's, the crowd changed task every few ticks;
  which loads are asked for, once a tick (D-450): a busy colony played
  at 4 ticks a second. Not taken: lamps of three times the fuel (D-447),
  the architect weighing every fourth tick and rock marked to keep miners
  busy (D-451). The viewer's `fields COMPONENT` shows a component by its
  field names.
- **Lamp oil** (D-454): lampnuts pressed into jars at the millstone or
  the apothecary, poured into barrels on a stockpile; lamps refilled at a
  barrel, never at a torch (D-457); oil cans hauled from a barrel to a
  torch burnt half down; lampnuts sown on the surface grow into lampnut
  bushes. A lamp burns only awake, below the surface, out of a torch's
  light (D-457). Oil is still scarce: the dwarves eat most lampnuts, and
  torches mostly burn logs. An empty lamp costs its dwarf nothing yet:
  only torches keep the dark off (D-427).
- **Pay** (D-458, D-459): a dwarf the colony owes fetches its pay at
  the nearest coffer where pay is to be had (`collect`); whoever carries
  a coffer's key pays those who come to it, the treasurer at the first,
  a paymaster the colony appoints at each other. The architect marks
  another coffer on a level with none where dwarves stand in arrears or
  have their beds; the treasurer carries it the pay owed on its level.
  The viewer's `colony` lists each coffer and its coins. An account
  counts the paydays its pay is in `arrears`; a dwarf in arrears sinks
  fast (`unpaid`, 4 every 10 ticks a payday waited), and wants its pay
  `pay_want` more, once: thirst and hunger come first. The viewer's
  `colony` says how many are in arrears; a
  dwarf's sheet, what it is owed. Most dwarves are owed nothing, their
  wage going to the food charged to their account.
- **Iteration 180** (D-461 to D-465): on a page a tick is worked out a
  system at a time between frames (`Session::advance_within`,
  `Engine::slice`), and fast-forward runs what fits a frame; a well is
  drawn as a well; the inventory's things are larger and told of under
  the pointer; masons smooth the rock round rooms (`SMOOTH_MARK`, no
  blocks); a world says whether its top level lies under the sky
  (`sky`), where a dwarf sinks, a bed weighs less while one below is
  free, and beds are not counted once the home is below (`home_depth`
  2); rock is dug for its stone while something lacks only blocks.
  `scripts/web-frames.js` measures the page's frames.
- **Iteration 182** (D-467): the colony digs down first. Under the
  sky the way down is a must-have as soon as there are a stair's blocks;
  once stairs whose feet it has seen lead to the level it is to live on
  (`home_depth`, 2), the plan is drawn from the stair's foot there
  (`plan::seat`), and living below the architect lays rooms out into
  rock it has not seen and workshops at the foot of every stair it
  reaches. To one hour, seeds 1 and 2 (`watch6`, `watch5s2` under
  `target/snaps`, not whole scored runs): 79 and 42 alive, none dead,
  mean mood 961 and 960, deepest level 6 and 8, rooms 1 and 35; before
  on seed 1, 56 alive, mood 804, no level below till the 30,000th tick.
  A body asleep claims its tile and no dwarf lies down in another's bed;
  loose beds stand two tiles apart (`bed_apart`); a seller with its pick
  in both hands puts it down to hand a ware over; a deal is drawn, its
  buyer tied to its seller in gold (`ties` in the appearance).
- **The page's engine runs in a worker** (D-480), on up to six threads
  where the browser shares memory, on one where not, and on the page
  itself for scenes or if the worker fails. A tick on one thread costs
  some 30 ms of 67 (D-479); the viewer's ticks a second, worked on every
  core, do not tell. A speed-up must leave the saved worlds the same to
  the byte.
- **A dwarf stands a moment** (D-476) before each new task and with
  each thing picked up (`muse`, `muse_rest`, `take_pause`): runs before it
  are a little brisker. Set `muse` and `take_pause` to 0 to compare.
- **A dwarf keeps to its task** (D-482) till it is done, cannot be done
  or something is urgent (`commit`, `pressing`; `urgent`, `alone` and
  `post` in `data/minds/tasks.ron`). Runs before it dropped three tasks of
  four; set `commit` to 0 to compare. The mean mood is some hundred below
  what it was: they loiter less by what is beautiful and talk less.
  `dropped N` in the viewer counts tasks dropped, and says where the time
  goes.
- **Torches stand where dwarves spend time in the dark** (D-483), drawn
  in with whatever the architect sets down, and are kept fed. `dark N`
  tells how much of the time is dark, and at what. The dark is seven
  times as bad since D-484, and blood rare: cuts clot (`clots`), picks
  slip less (`accident`). Beauty decides a colony's mood, most of it walls
  smoothed, a room's drawn in with each step (D-485). Masons are wanted
  by what waits to be built, not by the benches (D-487), and every trade
  by its pieces waiting and each workshop built; a dwarf whose trades have
  no work takes up one that has, and those who come together bring trades
  apart (D-488). The mean mood over an hour is 568 on seeds 1 to 7, at its
  end 815 (`ja1` to `ja7`, to 54,000), 626 and 832 before D-488. Pay waits
  no more on one with a full pack (D-489). With D-490 it is 614 and 850
  (`ka1` to `ka7`).
- **Dwarves on their way** (D-490): each free rock goes to one miner, ways
  lead round those standing still, two who meet change places, and none
  sets out for what it cannot walk to. `walks N` in the viewer counts those
  held up, stepping back and turning elsewhere, by task.
- **Storerooms** (D-493, `core/src/stock.rs`): each stockpile is for one
  sort of thing (`data/content/sorts.ron`), a room dug off the hall, its
  tiles packed in bins and barrels. The colony is due a level deeper every
  `deeper_every` ticks, and mints copper (D-492). Another way through is dug
  where the walk round is long (D-494). `ra1` to `ra7`: mood 618 and 825.
- **Water runs** (D-497, `common/systems/src/currents.rs`): more than
  `cling` on a tile runs on, down holes and stairs, evens out, and rises
  under pressure where its air can get away. Pools are `Basin`s. Under a
  pool a cistern is cut on a level where thirst strikes with no water, and a
  drain bored to it.
- **Furniture** (D-498, `plan/src/plan/architect/furnish.rs`,
  `data/content/fittings.ron`): dining halls, chests, hangings, mats and
  ornaments, marked by the plan (mark 16, `what` the kind), hauled as a
  workshop's part, then `Fitted`: no stock and no load. The viewer's
  `furniture` lists them.
- **Desirability** (D-499): the `appeal` system maps what each tile does
  to a dwarf's mood, key v. Since then `feel` sees only what is on the
  dwarf's own level with no rock between: runs before saw through walls.
- **Districts** (D-501, `data/content/areas.ron`, `core/src/district.rs`):
  each level laid out for living, works, crafts, food and stores, key z; the
  architect pays `district` to build outside an area. **Calm beds**
  (D-502): nooks where few pass; sleep in din or by a stranger is fitful.
- **Wells** (D-503, `plan/src/plan/architect/waterworks.rs`): a well stands
  over a shaft, filled only by pipes from a spring's valve or a pump over a
  spring below, which any dwarf works. The viewer's `furniture` lists them.
- **Own ideas** (D-504, `plan/src/plan/architect/whim.rs`): each dwarf now
  and then draws a nook, a thing for its room, a workshop, a plot or a way to
  ore, its own to build (`Owner` on the marks, `Venture` on the dwarf).
- **Dwarves come with nothing** (D-516): the first pick, pack, belt and flask
  come off the carpenter's bench, wanted before all else, and a dwarf fits
  itself out (`outfit`). The first quarter of an hour is glum for it; judge
  a colony from tick 27,000 on.
- **Waste, soil, smells** (D-511, D-512): scraps go to a heap of their own,
  rot to soil, and crops below grow only on plots of it. Key x shows how it
  smells (`data/content/smells.ron`).
- **What a dwarf knows** (D-515): loads, puddles, blood and sights only as its
  memory or its eyes tell it. **Talk takes two** (D-513), called for first.
- **Roofs** (D-518, `core/src/strain.rs`, key l): past what it bears a roof
  comes down; the frame's squares never strain, halls four tiles from any
  support do, and the architect stands a wall there (`architect/props.rs`).
- **No money at first** (D-521): coins, coffer and beds are all made. The first
  coffer is due once dwarves live below with a bed each; nothing is charged
  before there is money. Money comes between ticks 40,000 and 90,000.
- **Work begun is kept** (D-520): `Begun` at a bench, site or tree, `Dent` in
  rock, gone on with by whoever takes it up.
- **Lives** (D-523, `body/src/aging.rs`): the founders die of old age from
  tick 105,000 on, and are laid under cairns (D-524). Play to 216,000 to see
  whether a colony lives on: look for couples of no near kin (`Kin`, `Regard`
  both ways past `bond`), as they court (D-528).
- **Packs, belts, trousers** (D-525, D-526) hold from one thing up and wear
  out. With one place in a pack, whatever a rule does with a full pack
  happens all the time: watch for dwarves waiting by something.
- **Thoughts** (D-527, `mood/src/muse.rs`, `data/content/thoughts.ron`): for
  whoever watches; nothing decides from them.
- **See a change in a minute** (D-530): `try.sh SNAPSHOT 'go 900' ...` plays an old
  colony on under today's code, minds and content (`graft`); keep the last
  round's `t*.snap`. `follow NAME N` tells what one dwarf does.
- **Death** (D-531 to D-534, `mood/src/mourn.rs`): `Dead` on the body, `Loss` on
  each who knows or misses it. Found, told, stripped, buried after a funeral
  of `wake_lasts`; grief wears off only after. **Old age** (D-536): `Stiff`,
  `Brawn` and `Temper` change on birthdays past fifty (`body/src/aging.rs`),
  and ailments are wounds of kinds 5 and 6 (`body/src/injury.rs`).
- **Caverns** (D-537 to D-539): `caverns` in `scripts/worlds.py` carves them,
  the first beside the way down (levels 4 to 9); `delve` (land) finds one,
  `arrive` (body) lets out who lives there, `fray` (body) lands blows, and
  `tasks` offers `prey`, `foes`, `havens` and `haunts`. A snapshot keeps its own
  earth: caverns are seen only from tick 0. The scene `lair` is one small
  cavern nobody has found. Beasts have a `Mind`: whatever goes through all
  minds must ask for no `Species` where it means dwarves.
- **How creatures look** (D-559 to D-561): their pieces, movements, tools and
  clothes' looks are in `packages/games/colony/data/figures.ron`; their pieces are
  models in `data/art/models/*.glb`, of flat folded sheets (D-590, D-593): change
  them as `scripts/art/MODELS.md` says and run `cargo xtask art`. So are things,
  furniture, workshops and the ground (D-596), painted into the sheets of `data/art/`.
  `packages/adapters/render-wgpu/src/figure/` paints them small, their eyes moved by
  shape keys (D-595), and its `cast.rs` reads what each wears, holds
  and is at. A new tool or garment needs a line in
  the file's `holds` or `wears`, a new task one in the dwarf's `acts`.
  Nothing is shown that is not worn (D-572); `aims` says what a task faces and
  `turned` which way a clip always faces (D-571).
- **What it goes deeper into** (D-563 to D-565): `packages/shell/src/deeper.rs`,
  its pictures in `card/lens.rs`, its words in `broadcast.report` and what it
  reads in `broadcast.deeper`. What flies at a blow and
  lies there after is in `burst.rs` (D-573). A new kind of component a thing may have wants a
  line in `purposes`, or nobody is told what the thing is good for.
- **What is said and seen together** (D-585): `broadcast/cut.rs` picks the moment,
  `ahead.rs` is the tape, `plan.rs` what comes next. Look at the `sync:` lines
  `--show` ends with after any change to the channel.
- **What it puts over the picture** (D-587): `packages/shell/src/variety.rs` has
  the drawings, letters and the mole; `stamps`, `variety` and a story's `feels` in
  `appearance.ron` say what goes with what.
- **The bout** (D-589): `packages/shell/src/versus.rs` has its moments, places and
  colours, `broadcast/bouts.rs` which fights and who; a creature that is to look good
  in it wants a `guard` and a `punch` or `bite` clip.
- **Fights** (D-584): `body/src/melee.rs` plays them, `core/src/melee.rs` has
  what a body can do, `data/content/moves.ron` the moves; a new one also wants a
  line in `figures.ron`'s `fights` and, for its look, a clip (one that has none
  strikes, or stands). `fray` only tells of the dead and clears them away.
- **Tension** (D-578): envy is in `mood/src/feel.rs`, its settings in the `feel`
  system's config (`envy`, `envy_every`, `envy_least`, `envious`) and in the
  tuning (`beauty_till`, `beauty_every`). To weigh a change of mood, play several
  worlds and look at the spread, not the mean; to find what lifts a mood, branch
  from a tape with each setting off in turn.
- **What it reports** (D-554 to D-557): `packages/shell/src/report.rs`, its
  pictures in `card/goods.rs`, its words in `broadcast.report` of the
  appearance. Add a line to `words` or `details` freely: it is said only if
  all it names is so. What dwarves think: `thoughts`, `pasts`, `hopes.ron`.
- **What it shows next** (D-550, D-551): `packages/shell/src/broadcast/plan.rs`
  stays with one dwarf a part of the show, and knows what comes: the engine
  is 45 s ahead of what is shown while the channel is on (`Session::foresee`).
- **What lies behind it** (D-545): `packages/shell/src/insight.rs` works out why,
  by `measures`, `sorrows`, `joys` and `shares` in the appearance; `card.rs` draws
  it. Read the channel's script for a colony: it says what is wrong with it.
- **Alerts and the channel** (D-540, D-541): `packages/shell/src/broadcast.rs`
  picks, `screen.rs` draws; all words and weights are `broadcast` in
  `appearance.ron`. Tasks are there by number: a task put in before another
  moves them.
- Dwarves stood, hopped or built at 100% without end for many small causes, all
  found by watching a snapshot for 300 ticks and listing who neither moves
  nor works, whose pauses are many, and whose job is past its needs (D-496).
- **Ticks.** No tick
  waits long on the plan since D-486 (some 30 ms at the most), but it is
  most of a tick with threads.
- **On a phone** (D-471) the page has one row of buttons and a menu of
  every board, map and graph (`apps/web/src/touch.rs`,
  `static/index.html`); `antwika_gui::touch()` says a finger presses
  the screen. A recipe's scene is `tight` (D-470); dwarves have a `Sex`
  (D-469); each word of the minds' vocabulary has a comment of its own,
  which the wiki links its formulas to (D-468).
- **The view** (D-466): dragged while following, it stays aside
  (`Ui::aside`); an aim may name whom a thing heads for (`toward`), and
  is drawn where that one is drawn; hovering what a workshop makes
  tells of the kind (`sheet::kind_details`); in pieces, sprites are
  paced by how long ticks take to come. Wells stand `well_apart` apart.
- **The frame** (D-460): the architect draws on squared paper from
  the map's middle, four tiles a square with its line (`frame`): a bay
  in a square, a room's walls on the lines, beds in rows, a stockpile a
  square, nothing on the two avenues through the middle, halls along
  rows of squares, streets of stone along the lines walked most. A room
  costs `home_far` a tile from its level's stairs; what mirrors another
  across an avenue is worth more (`order`, `balance`). Blocks are saved
  up for what gains more of each. A laid floor is drawn as flagstones a
  tile wide (the family `paved`). Judge a change to the layout by
  screenshots: `antwika-desktop --composition ... --screenshot FILE
  --ticks N --level Z --zoom 32 --center 60,45` (build it alone:
  `cargo build --release -p antwika-desktop`).
- **The map is 60 by 45** (D-472; 120 by 90 from D-455, 40 by 30
  before), the camp in its
  middle: `width` and `height` in the tuning, which `scripts/worlds.py`
  makes the colony's world by; every world file says its own size in its
  `settings`, so a scene's cavern stays 40 by 30. `scenes/camp.ron` is
  the colony on its camp's ground alone, the map it had before: play it
  to compare with older runs. The view starts on the dwarves; Home shows
  the whole map.
- **A crowd** (D-452, D-455): make one with `python3 scripts/worlds.py
  crowd N FILE` (a cave 120 by 90 from a thousand, 240 by 180 from five
  thousand) and measure it with `CROWD=/abs/path/FILE WARM=400 TICKS=40
  cargo test --release -p antwika-cli --test games a_crowd_from_a_file
  -- --ignored --nocapture`: each system's ms a tick after `WARM` ticks
  not timed (a crowd's first ticks are not its usual ones), and a
  checksum: a speed-up must leave it unchanged. Ten thousand play at 13 ticks a second (76 ms a tick), a thousand at
  100. Any world
  file will do for `CROWD`, the colony's own too.
- **The architect is still most of the tick on the wide map** (D-455,
  D-456): with the founders at the 9,000th tick, 5.6 of 7.7 ms (it was
  11 of 13), where the camp's map takes 3 ms in all. Its survey, the
  places a room fits and the flood for dwarves shut in each look at all
  the known ground. Three seeds to 54,000 ticks take some 15 minutes
  side by side.
- **Four worlds at once** keep what systems keep between ticks
  (`Memo`, D-86): a fifth run side by side puts the others' out every
  tick, and all five crawl. Play at most four runs side by side.
- **A one-hour run takes some 20 to 25 minutes** with three side by
  side, on the camp's ground: judge iterations to one hour (`replay.sh
  DIR - 108000`). The runs scored before iteration 176 were all on that
  ground, the map before D-455: `WORLD=$PWD/packages/games/colony/data/scenes/camp.ron
  replay.sh ...` plays it still. On the 120 by 90 map a run to 36,000
  takes 6 to 9 minutes, three side by side (the camp's ground 3), and to
  54,000 some 15.
- **The last runs on the wide map** (iteration 177, `r1` to `r3`, seeds
  1 to 3 to 54,000): none dead, mean mood 733/651/677, lowest on average
  189/179/155, 50 to 71 dwarves, rooms 34/21/29.
- **The mood ebbs a point every eight ticks** (`ebb_every`): a drain
  slower than that, the dark's every ten, never shows.
- **One thing a tile** (D-405): `space.rs` is what stands where; every
  system that builds asks it, and the viewer's `overlaps` (and the
  four-seed test) list any two things on one tile. **One crafter a
  workshop** (D-406), and another workshop of a number all of whose are
  busy (D-407, `busy_share`; `workshops` in the viewer shows each one's
  ticks worked).
- **Dwarves say what is news to those who hear it** (D-408), one thing at
  a time, when the urge comes (D-409): `talk`, a new trait of the
  Temper, scales the urge and the want of company; `talk` in the viewer
  counts the bubbles.
- **Needs run at a third of the pace** (D-401): `sweat_slow`, `burn_slow`,
  `wear_every`, `toil_every` 3 and `lonely_every` 12.
- **Tuning is data** (D-390): every weight is a setting in
  `data/tuning.ron` or the composition, the minds' weights by name;
  `sweep.sh` tries settings live from a snapshot. A change to the minds
  needs runs from tick 0: snapshots carry the minds.
- **Runs split early on small changes:** the same rules gave 491 to 955
  tiles over three seeds. One run's number moving is weak evidence.
- **Pace:** 15 ticks a second (D-290): the scored run is 216,000 ticks.

## Open problems (the scorecard's latest Next)

00. Most of a grown colony stands idle (iteration 180): at the
   54,000th tick of seed 1, 34 of 61 dwarves were "mining (on the way)"
   with no rock marked that nobody else heads for, gathered where the
   last rock was, on the surface or below; only one in seven looks
   finds a dwarf at work. Digging for blocks (D-464) marks rock only
   while something lacks blocks.
0. A cask carrier froze a step from a deep pool and died of thirst
   (seed 2 of iteration 175, Brakk at 6,5 L16 from the 93,000th tick,
   `n2/t81000.snap`): its walker never moves, and holding the cask it
   never turns to drink. The pool counts as reachable. A walker on a
   tile grown solid under it froze so too, and steps off now (D-460):
   whether that was this one's cause is not known.
1. Seed 1 cooks nothing: no hearth is ever built (every food worth a
   coin, no want names a roast). Two ways to one, dearer dishes (D-396)
   and cooked food's mood (D-398), built it but cost every seed its mood:
   what a colony builds first, and why it matters so, comes first.
2. Deep dwarves die on seed 1 when the colony digs deeper (D-395's half,
   not taken, twice): starving on mushrooms far from food, hands failing.
3. An idle dwarf takes the least bad of its errands, worth less than
   nothing (drinking full); a rest of its own (D-400, not taken).
4. Rooms are fewer on the frame (D-460): 15/15/19 at the 54,000th
   tick for 25/25/36 before it, streets sharing the blocks and a room
   dearer far from the stairs.
   Coffers are built on levels where dwarves live or wait in arrears
   (D-459), two to four by the 54,000th tick, and nobody is in arrears;
   the mood is no better for them than with the one. A paymaster is
   whoever is thought most of, wherever it lives and works: dwarves
   wait at a coffer whose paymaster is elsewhere. A coffer nobody is
   near any more stays.
5. A thing a thief gives back is set down where it stands, not carried to
   its owner (D-394).
6. Caves: the plan knows none; exploring weighs ore found (D-368, D-395).

- **What changed in iterations 144 to 158:** a store's food paid from
  the account (D-392); a worn-out pick ranks below one that lasts (D-393);
  a thief convicted gives the thing back and pays the fine, by the
  owner's choice (D-394); unseen rock worth the ore found so far (D-395);
  walled in below, nothing above is a climb away (D-397); bad water harms
  only one who drinks it (D-399). Not taken: D-396, D-398, D-400, and
  D-395's half.
- **Mind changes need whole runs:** a snapshot carries the minds it was
  saved with, and a rule's new operation moves every later slot, so runs
  part from the start; judge by three seeds.

- **Recipes' demonstrations** (D-376): `scenes::recipes` plays every
  recipe in a scene of its own (a minute); a recipe never made shows
  there first. A dwarf with no pick, of any trade, or whose pick is gone
  from where it saw it, asks for a pick first; what the rock leaves
  counts as had in the steps to a thing (D-379 to D-381). A spare pick
  is put away in its owner's chest (D-382). A dwarf shut in from water
  and the stairs has its way out marked, and puts down what weighs it
  but its pick (D-385, D-386); none unwinds with nothing to unwind
  (D-387). A craft is worth the trader's offer or the most bid
  aloud, the more; a kept thing asked for aloud is worth making.
  Makings on a stockpile are hauled to the workshop of a thing asked
  for; what its store holds toward it is not spent on other recipes
  there; a kept thing begun is finished (D-378).

## How the colony works, in brief

- **Workshops** are bays of three by three, walked through, worked at
  their middle (D-292); the plan keeps the bays free of all else. There
  may be several of a kind; a dwarf uses the nearest, and the plan
  builds more below where the dwarves walk, taking apart those on the
  surface or unused (D-296; mark kind 9). The founders have blueprints
  too, and the plan is drawn from the drafting table's level (D-297).
- **Patience** (D-298): a dwarf with no headway for `patience` ticks
  gives up where it goes and sets that place aside for `set_aside`.
- **Fog** (D-293): the colony knows only what its dwarves have seen
  (`Known`, set by `discover`); dwarves weigh nothing under fog, and the
  plan prospects into rock it has not seen and opens ways down to
  levels no dwarf has seen. Scenes know their ground unless
  `known: false`.


- **A tick** runs systems side by side; a dwarf's choice is made in
  `think` (each dwarf every few ticks) and carried out by `tasks` the
  tick after (D-131). These two take most of a tick's time (`profile`).
- **Minds are data:** rules, senses and habits in `data/minds/*.ron`,
  compiled into the world by `scripts/worlds.py`. A rule's score is a
  sum of senses; the best rule wins. A `busy` clause in `tasks` holds a
  dwarf at its task; one stuck at a rule scoring 1000 is held by one.
- **Habits:** the first whose `when` holds claims the hand, even if none
  of its branches fits; one early in the list can keep the hand from all
  after it (D-250).
- **Lifting:** a dwarf goes only for what its hand grips and its body
  bears (`lifts`, D-252); `grasp` refuses the rest, every tick.
- **Hauling:** a load goes to the workshop making what is asked for
  aloud of it while short, else the first that takes it (D-254); only
  loads a dwarf can walk to, by stairs (D-255); out of another store too,
  and before all else while asked for (D-266).
- **The opener** is the first miner, or else architect, with room in its
  pack for a stair's blocks (D-257). It takes blocks lying about (D-256),
  and digs down where that parts no floor (D-255).
- **Carrying together:** a hand bears a load within two tiles, lending
  its grip (`grasp`, act 3); a dwarf helps a hauler whose load needs
  more hands, the more the more it cares (D-265). A stack of a kind that
  does not stack moves whole (D-263).
- **Justice:** a judge seen stealing is voted out by those who care more
  than they are fond of it, and tried by the next (D-264).
- **Mining elsewhere:** a miner with no rock on its level goes to marked
  rock the stairs lead to, or takes no mining (D-268); no way down is dug
  beside marked rock (D-269).
- **Stairs by traffic:** the plan marks another stair where the crossings
  between two levels would be spared more walk than its blocks' fetch;
  the opener builds it while blocks can be had (D-276). A full stockpile
  is given nine tiles more (D-275).
- **Places:** a rule targets a place set (`data/minds/places.ron`);
  some sets `climb` (looked for wherever on another level the stairs
  lead, each a climb away: beds and water, D-224, D-249).
- **The plan** (`plan.rs`) marks rock to dig, sites for workshops,
  bedrooms (dug below, by the miners at work), doors, beds, walls and
  supplies. Builders each choose a site by its turn and its walk and
  climb (D-228); blocks for marked rooms are kept from workshops
  (D-223).
- **The weighing architect** (`plan/architect.rs`, `layout.rs`, D-332
  to D-335; on since D-349, `weigh` 1; scene tests of the ladder's rungs
  play under it with `Scene::ladder`): it lists its options, lays
  out rooms and bays by wave function collapse
  (`data/content/layout.ron`), prices each in ticks of work, and marks
  the best worth for its price within the blocks to spare and the share
  of gold the dwarves vote for building (`Polity.build`); must-haves
  (beds, a stockpile, the mint) first. Walls and floors of stone are
  decor (D-333); rooms nobody uses are taken apart when blocks are short
  (mark kind 11). Bedrooms are every `bedroom...` pattern, two by two
  to an L of eleven, each worth its floor as far as the richest dwarf
  could pay (D-347). Room checks in the plan follow the floor a door
  opens onto (`room_floor`), of any shape. Walls are drawn joined
  (D-346); builders clear a wall's site first (D-348).
- **The maps** (`maps.rs`, D-245): the `maps` system counts, on a
  `Footfall` entity a tile, the dwarves' steps and where thirst, hunger
  and tiredness sent them off and how far; halved every `fade_every`
  ticks. The distance fields are worked out by the plan when asked, and
  kept. The plan puts supplies and workshop sites where they spare the
  most walk (D-246). The viewer's `heat [Z]` shows them.
- **Conserved:** water and energy are never made or lost (D-79); water
  moves only through the shared `water` system.
- **Property and money:** wages, rooms, purses, theft and justice per
  the owner's design (memory `colony-property-design`); spills,
  slipping and mopping per memory `colony-spills-design`.

## Where things live

- The colony is in crates under `packages/games/colony/crates/` (D-431):
  `core/src` holds what every system shares, each module's helpers, and
  the other crates only kernels. `tasks/src/tasks.rs`: `think` and
  `tasks`, the minds (large); `core/src/tasks/choice.rs` how a choice is
  weighed; `core/src/tasks/supply.rs` supplies; `core/src/tasks/ground.rs`
  the ground a mind sees.
- `plan/src/plan.rs` the plan and `plan/src/plan/architect.rs`;
  `craft/`, `mood/`, `body/`, `land/`, `society/` the other kernels, each
  over its module of the same name in `core/src` (`craft.rs`, `apart.rs`,
  `dig.rs`, `wear.rs`, `slip.rs`; `society/` property, treasury, votes,
  housing, heirs).
- `packages/games/common/systems/src/`: shared `water`, `walk`,
  `health`, `rest`, `energy`, `perceive`, `hear`.
- Data: `data/content` (kinds, recipes, workshops, builds, strata),
  `data/minds`, `data/creatures`; settings in `compositions/colony.ron`.
- Sound (D-705): `data/sounds.ron`, the colony's slots and the cues that
  sound them; recorded sounds go in `data/sounds/` and are named in a
  slot's `files`. A new thing that should be heard is a slot and a cue
  there, no code. `packages/adapters/audio` hears a world,
  `packages/shell/src/sound.rs` the player. The viewer's `sounds N` counts
  what each slot is heard, `listen` writes a WAV.
- Tests: scenes in `scripts/scenes/*.ron`, scene tests in
  `apps/cli/tests/games/scenes/`.
- The viewer: `apps/cli/examples/look.rs`, driven by the skill's
  scripts.