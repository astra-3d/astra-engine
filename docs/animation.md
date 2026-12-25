# Animation: the plan

All eight stages are built (2026-12-24). The goal is a system that a team could choose over the one of Unreal, for one hero as well as for thousands of monsters. Everything is our own design; papers are fine as a source, code of other engines is not.

## What decides the design

- **Rules need animation too.** When a sword hits, where a step leads and how far a jump goes are decided on the server, which has no GPU. So clips, graphs and events are in a shared crate, and only drawing is in the client.
- **Heroes and crowds need different things.** A hero has a graph, feet on the ground and a hand on the door. A monster among 5,000 needs a clip and a soft change to the next one.
- **Both look the same to the renderer.** It gets the bones of each instance in one buffer and does not ask where they come from.

## Parts

| Part | Where | What it does |
|---|---|---|
| Bones in the scene | `ae-render` | Vertices with up to four bones, a buffer of bones, bounds that hold the moving shape. Every pass that draws the scene gets it, later shadows too |
| `ae-gem-animation` | shared | Skeletons, clips from glTF, graphs, events, movement of the root. Runs on a server |
| `ae-gem-animation-client` | client | Sends bones, and works out crowds on the GPU |
| `ae-gem-animation-editor` | editor | The panels "Animation", with graph, timeline and preview, and "Movement", in which clips are made |
| `ae-gem-film` with `-client` and `-editor` | all three | Films. A gem of its own, as it also needs sounds and effects, and a game can do without it |

**Heroes** are worked out on the CPU, many at once with `par_iter`. A graph becomes a flat list of steps when it is loaded, so that running it follows no pointers and allocates nothing.

**Crowds** are worked out on the GPU. The CPU sends a few numbers when somebody begins another clip, and nothing while they go on. A soft change begins at the pose that was last shown, so it can be interrupted at any time without a jump and needs no second clip.

A character can go from one to the other, for example when it comes near.

## Stages

Each one ends with something to try in the editor, a benchmark, and a look at it in motion.

1. **Characters move** (built). Bones in the scene, skeletons and clips from glTF, crowds on the GPU, soft changes. An `Animation` part, functions for scripts, and walking and running that fit the speed so that feet do not slide.
2. **Graphs** (built). States with conditions, blends by one or two values, layers for parts of the body, added poses, clips played over everything once (attacks, waving), events at a time in a clip, movement of the root.
3. **The world touches the body** (built). Feet on uneven ground, hands at places, looking at something, things held in the hand, and bodies that fall through the physics gem and get up again.
4. **The editor** (built). Graphs with a live view of what runs, a timeline for clips and events, a preview of a character.
5. **One clip for every body** (built). Clips move from one skeleton to another with other proportions. Compressed clips. Fewer bones and fewer updates far away.
6. **Choosing by itself** (built). Motion matching: the next pose is searched in a library of movements by where the character wants to go.
7. **Faces and control** (built). Shapes that blend, for faces, and movements that are made in the editor.
8. **Films** (built). A timeline for cameras, characters, sound and effects together.

## How the editor shows a graph

- **Cards and arrows, not nodes with ports.** `astra-nodegraph` was tried first. It suits data that flows one way, but states go back and forth: each way needed a port of its own, and the wires back ran behind the cards. Now one arrow stands for all ways between two states, and a click on it shows their conditions. It is drawn on the canvas of Astra (`astra-canvas`).
- **The preview is a real game.** It has the gems of the project and ticks like the game, so what it shows is what the game does, with feet and ground.
- **A change is seen at once.** `change_graph` gives characters another graph while they move, in the preview and in the game that runs. `Figure::change` keeps the state with the same name, the values and the pose, so nothing jumps.
- **The file is the truth.** Changes are written shortly after they are made, and a change from outside is read again. A graph with a mistake is kept and shown in red, while characters go on with the last one that could be played.

## How a hero is worked out

- **A graph** (`.agraph`, JSON) is checked once for each model: names become numbers, and what is not there is an error with its name. Many characters share the result, a `Plan`.
- **A tick** has two parts. The cheap one goes through states, ways, events and the way of the root. The dear one works out the pose, and only for those who may be in the picture. A server can leave it out with `Figure::set_watched`.
- **Mixing keeps the feet in step.** All movements of a mix are at the same part. If a state `fits`, a step takes as long as it must so that the mixed feet are as fast as the ground.
- **A soft change** goes on from the pose shown last, as in the crowd, so a way can be left in its middle.
- **A trunk keeps its direction.** A layer with more than half of the joints, such as the upper body, is turned in the model as its own movement says. Following the hips of another movement, a guard leaned forward as soon as the character walked. An arm follows the trunk.
- **The CPU sends two poses** of each hero, after the last two ticks, each joint seen from the one above. The GPU mixes them for the moment that is shown, and does the rest with the shader of the crowd. So frames between ticks cost the CPU nothing, and somebody can go from the crowd to the heroes and back without a jump.
- **Nobody has to be a hero for good.** Who only waves with an arm is one for that time.

- **States inside of states cost nothing.** A nested machine is laid out flat when it is checked: its states get long names such as `Air/Land`, ways from outside are asked first, and junctions become direct ways. So a tick only ever goes through one list. At most 4,096 ways can come out of junctions.
- **A limb swings on.** A soft change that begins at the pose shown last stops a fist in the air, as the pose has no speed. So the speed of each joint is kept, goes on for some hundredths of a second and dies away while the next movement takes over. It costs one more pose for each layer in memory.
- **Curves and moments** belong to the movement in the graph, so a mix of movements mixes its curves by the same shares.

## How a movement gets to another body

It is done once, when the model is read, and the result is an ordinary movement of the new skeleton. So it costs nothing while the game runs.

- **All seen from the model.** Each part of the body turns as far as that of the other one has turned since it stood still. It does not matter which way the axes of a joint point in a file. A back with three joints bends like one with five.
- **Arms and legs point the same way.** Some models are drawn with their arms out, others with their arms down. Without this step the arms would be wrong by that angle all the time. If the nodes of a file stand in the middle of a movement, the pose in which the skin was put on the skeleton counts.
- **Steps are as long as the legs are.** The hips and ankles go the ways of the other body, times the length of the legs. The legs are bent for that at the end. The hips are wider or narrower only in one place and not in the ways of the feet, or each step would slide a little.
- **Feet have a length too.** When the heel goes up, the ball of the foot stays where it is. A long foot on a short leg lifts its ankle further for that. Before this was done, the knight slid with every step; now a foot that stands moves with 7% of the speed of the ground, and with 1% on the body that the walk was made for.
- **Hands that are close to each other** are brought together again, however wide the shoulders are.

Left out for now: hands that touch the own body, such as on the hips.

## How movements are packed

- **What stands still is written once.** Most joints never change their place, and many do not turn in a movement.
- **16 bits for a number.** A turn has four and a place with its size four, between the least and the most of this joint.
- **Only as many samples as needed.** A slow movement has fewer in a second. All joints and what hangs on them stay within half a millimetre for a person, or the next denser one is taken.
- **No unpacking.** CPU and GPU read the samples as they are, at any time of the movement.

The 46 movements of the mannequin need 628 KB instead of 3,469 KB.

## How a movement chooses itself

A state can have a list of movements instead of one, minutes long if need be. When the graph is loaded, 30 moments of each second get 28 numbers: where the body will be and look in 0.3, 0.6 and 0.95 seconds, how fast and high the hips are, and where both feet are and how fast. Numbers of one kind share one scale, so that metres and metres per second count alike.

Ten times in a second, or at once when the wish changes suddenly, the numbers of now with the way that is wished for are compared with all moments, and the nearest one goes on. Staying where it is has a small advantage, or it would go to and fro. The moments are in boxes of 8 and of 64, and a box that cannot hold a nearer one is skipped. The pose goes over softly, as between states.

- **The body stays with its entity.** A recorded person walks through a room. The way through it is taken out of the pose, evened out over a third of a second, so that the swing of the hips stays.
- **Movements on the spot count too.** Their ground speed says how far they would go. So loops for running fast can stand next to recorded walks.
- **Feet stay where they stand.** No movement is exactly as fast as the character. It is played 0.75 to 1.5 times as fast, and a foot that stands is held in the world until it is lifted, or is a fifth of a leg away.
- **Who has just begun to run** still has the pose of a walk. Its hips and feet are compared as if it were as fast as the character is.

**Patents** (looked at on 2026-12-24; this is not advice of a lawyer). The plain method has been public since 2016 (Clavet, "Motion Matching and The Road to Next-Gen Animation", GDC), and stands on older papers: Motion Graphs (Kovar and others, 2002) and Motion Fields (Lee and others, 2010). Electronic Arts has US 11,562,523 and 11,995,754: a search of its own for each limb, by a phase that comes from its contacts with the world. Others of theirs are about networks that learn poses. So there is one search for the whole body here, by plain distances, and no phases and no networks. Whoever changes this has to look at them again.

**A limit:** the script moves the object and the movement follows. Who runs and is turned round at once has feet that slide for up to a second, 0.2 to 0.45 m/s in the middle of 24 runs, because no recorded person can do that. Other starts, stops and turns stay below 0.3 m/s, and a steady way far below that.

## How a face is worked out

A face has some 50 shapes, and each corner of the head is moved by only a few of them. So the renderer keeps a list for each corner with only the shapes that move it: one place and one normal in 12 bytes. The vertex shader goes through that list and adds what is seen of each shape. A corner that no shape moves costs one look into a table.

- The CPU works out one number for each shape and tick: from the movements, over those what scripts want, and over that the eyes that blink. It sends them only for faces that are at least 90 pixels large and show anything.
- Bounds are as wide as the shapes can go, so nobody disappears at the edge of the picture.
- Names of shapes are those of the file. `mouthSmile_L`, `MouthSmileLeft` and `mouthSmileL` are the same, and `mouthSmile` means both sides.
- Curves in movements keep only the keys that they need.

## How a clip is made of keys

A `.aclip` file has no poses. It has keys that say how joints, hands, feet and shapes differ from another movement, or from how the model stands. That is why the same few keys can change a walk or stand alone.

1. The pose below is taken: another movement at this time, or the model at rest.
2. Joints turn and move, parents first.
3. Hands and feet that are held go to where they were in the pose below, and by as much as their keys say. Arms and legs bend for that. So the hips can go down, and the feet stay.

Between keys goes a curve that never goes further than its keys (Fritsch and Butland, 1984). A hand that rests between two equal keys does rest, and nobody has to pull at tangents. When the model is read, the clip becomes an ordinary movement with 30 poses in a second. From there on nothing knows that it was made by hand: crowds, graphs, scripts and other bodies can use it.

## How a film works

- **Everything follows from the time.** A film (`.afilm`, JSON) says for each moment where a camera is, what somebody does and how far that movement is. So jumping to a time in the editor shows what the game will show, and nothing has to be played up to there. Only effects need a few pictures until they are seen again.
- **The film has the last word.** It acts at the end of each tick, after scripts and physics and before poses are worked out. Scripts that would pull at the same object can wait.
- **Cameras are only in the film.** The camera of the game stays where it is and keeps what its scripts do. While a shot is seen it gets the component `Elsewhere`, and the renderer, the ear, names over things and rays from the pointer take that place.
- **Between ticks** cameras are worked out for each frame, at the time that is seen, so they are as smooth as the display. What they look at is taken from where it is drawn, not from the last tick.
- **The preview is a real game**, as with graphs, but scripts, bodies and characters of the physics are taken out of the scene first. When something changes, the old film puts everything back before the new one begins.

## How things swing and give way

- **What hangs on a body** (`sway.rs`) is a chain of joints, each with a spring of its own that is solved for the end of the tick, so it stays calm at any tick rate and with any setting. The pull of the earth counts from the pose in the file, so nothing sags that was drawn hanging.
- **What it must not go through** is found from the corners of the mesh (`flesh.rs`): each bone knows how thick the body is around it. At most ten bones near a chain count. Where the drawn pose is already nearer than that, the drawn distance is the limit, or a cape would stand off.
- **A blow** (`hit.rs`) gives the joint and up to five above it a spin, less for each one, and a spring takes it back. It is added to the finished pose, before the feet look for the ground, so they stay where they are. No physics takes part, so it costs nothing for those who are not hit.
- **Arriving** (`Aim`) corrects what is left of the way, spread evenly over the time that is left. So it is there exactly, whatever else moves the body on the way.
- **Sections** are two numbers in a movement that is played over everything. What comes after waits in a queue with it, so a combo needs no graph.

## Who is far away

By how large somebody is in the picture, and not by the distance, so it is right for giants and for binoculars.

- **Fewer joints.** First the fingers stand still, then hands, feet and the head. What reaches less far than two and a half pixels is not worked out, and its skin goes with the joint above.
- **Fewer poses.** Below 70 pixels there are 30 in a second and below 35 there are 15, taken in turns, so that no frame has to do all of them. Heroes on the CPU do the same with ticks, and what is shown goes on from pose to pose. States, events and ways go on in each tick, so rules do not change.

## How the world touches a body

- **Which joint is what** is found by the names that Blender, Mixamo, Unreal and VRM use, and is called a `Build`. So `right hand` means the same for every person, and nothing has to be set up.
- **All of it comes after the graph**, on the finished pose of a hero, and on a server too. A crowd on the GPU has none of it. Whoever needs it for a moment is a hero for that time.
- **Feet.** Each foot looks down for things that stay where they are, and so do its toes, which may already be over the next step. The hips go down only as far as the longer way needs. Going down with the lower foot, as is often done, made people climb stairs on their knees. In the air the feet are left alone.
- **Eyes.** Chest, neck and head share the turn. It ends at 70 degrees to a side, and nobody turns to what is behind.
- **Hands** reach with two bones by the law of cosines, which is exact and needs no steps.
- **What is held** is moved after the pose, in the same tick, with all that is inside of it.
- **Falling.** Eleven bodies of physics take over the pose and its speed, with hinges for knees and elbows and sockets for the rest. The limbs do not collide with each other. The object, or the character around it, comes along with the hips. When hardly anything moves any more, the limbs are slowed down more, or an arm would roll for minutes. Whether somebody lies still is asked by how far the limbs have come and not by their speed: a hand under the body can tremble on the spot for good.
- **Getting up** needs no movement in the file: the pose goes over to a crouch, and from there to what the graph says, with no foot under the ground. With a movement that gets up, begun at the same moment, it goes over to that.

## Targets

Only targets until a benchmark has measured them.

- 5,000 characters of a crowd with 65 bones: at most 0.3 ms on the CPU and 1.5 ms on the GPU, without drawing. Measured with 53 bones below.
- 100 heroes with a graph, feet on the ground and layers: at most 1 ms on the CPU.
- A tick in which nothing begins or ends allocates nothing.

## Measured

`cargo bench -p ae-gem-animation-client` on an Apple M4 at 2560 × 1440, 2026-12-24. Everybody is in view, has 53 bones and 13,743 triangles, and the times are milliseconds in one frame, the middle of 60. The CPU has one tick and one frame.

| Characters | CPU | Bones on the GPU | Drawing on the GPU |
|---|---|---|---|
| 1,000 standing | 0.05 | 0.09 | 1.4 |
| 1,000 walking | 0.06 | 0.07 | 1.0 |
| 5,000 standing | 0.08 | 0.13 | 3.0 |
| 5,000 walking | 0.22 | 0.13 | 3.0 |
| 10,000 walking | 0.40 | 0.24 | 4.8 |

Before movements were packed and those far away were worked out less often, the bones of 5,000 took 0.66 ms and those of 10,000 took 1.48 ms.

With all triangles for everybody, drawing 5,000 took 27.8 ms. Those who are small in the picture have fewer, see "Detail" in `architecture.md`.

`cargo bench -p ae-gem-animation-client --bench heroes` on the same machine and day: characters with a graph. The body mixes standing, walking and running, one layer holds a guard, one adds aiming, and an arm strikes over all of that. Every frame has one tick.

| Heroes | Graphs and poses in a tick | Sending them in a frame | Bones on the GPU |
|---|---|---|---|
| 50 | 0.03 | 0.05 | 0.07 |
| 100 | 0.03 | 0.08 | 0.07 |
| 1,000 | 0.25 | 0.55 | 0.08 |
| 1,000 outside of the picture | 0.10 | 0.08 | 0.00 |
| 5,000 | 1.00 | 2.84 | 0.16 |

The same characters with physics, on ground with steps of 10 cm:

| Heroes | Without feet, a tick | Feet on the ground, a tick | All of them falling, a tick |
|---|---|---|---|
| 100 | 0.03 | 0.07 | 1.12 |
| 1,000 | 0.25 | 0.35 | not measured |

So 100 heroes with everything take 0.15 ms with sending, and the target was 1 ms. Falling is nearly all physics: 1,100 bodies with joints.

With a body that chooses by itself among 10,700 moments of seven movements, 1,000 of the first table take 0.31 ms in a tick and not 0.27 ms, both measured in one run, and 5,000 take 1.33 ms and not 1.14 ms. Making the graph ready takes 11 ms.

`cargo bench -p ae-gem-animation-client --bench faces`, same machine, 2026-12-24: heads with 57 shapes, of which everybody begins to change ten every half a second. Those far away are too small to blend, so theirs is what it costs to find that out.

| Faces | A tick | Sending them in a frame | Drawing on the GPU |
|---|---|---|---|
| 40 large ones at rest | 0.002 | 0.02 | 0.61 |
| 40 large ones that change | 0.003 | 0.03 | 1.16 |
| 1,000 far away that change | 0.05 | 0.05 | 0.38 |
| 5,000 far away that change | 0.20 | 0.15 | 1.54 |

Since limbs swing on (2026-12-25), heroes cost more. Old and new program in turn on the same machine, while it was also building other things, the best of three to six runs: 1,000 heroes took 0.36 ms and not 0.31 ms in a tick, and 5,000 took 1.52 ms and not 1.17 ms.

Tails and ears that swing, from the same benchmark on the same machine, 2026-12-25, with nothing else running: foxes with 16 swinging joints each.

| Foxes | A tick without swinging | With it |
|---|---|---|
| 1,000 | 0.13 | 0.42 |
| 5,000 | 0.58 | 1.67 |

When everybody is hit twice in a second, 1,000 of the heroes of the first table take 0.40 ms in a tick and not 0.33 ms, and 5,000 take 1.61 ms and not 1.43 ms, both measured in one run on that day.

From 64 heroes on, the work is shared between the cores, and handing it out touches the heap a few times in a tick, however many there are.

`cargo bench -p ae-gem-film`, same machine and day: people who walk along keys in a film and do a movement, without drawing.

| In the film | A tick | The same without a film |
|---|---|---|
| 10 | 0.003 | 0.001 |
| 100 | 0.011 | 0.001 |
| 1,000 | 0.094 | 0.007 |
| 5,000 | 0.471 | 0.032 |
