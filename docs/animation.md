# Animation: the plan

Stage 1 is built (2026-12-24). The goal is a system that a team could choose over the one of Unreal, for one hero as well as for thousands of monsters. Everything is our own design; papers are fine as a source, code of other engines is not.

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
| Graph editor | editor | Uses `astra-nodegraph`, like Astra VFX |

**Heroes** are worked out on the CPU, many at once with `par_iter`. A graph becomes a flat list of steps when it is loaded, so that running it follows no pointers and allocates nothing.

**Crowds** are worked out on the GPU. The CPU sends a few numbers when somebody begins another clip, and nothing while they go on. A soft change begins at the pose that was last shown, so it can be interrupted at any time without a jump and needs no second clip.

A character can go from one to the other, for example when it comes near.

## Stages

Each one ends with something to try in the editor, a benchmark, and a look at it in motion.

1. **Characters move** (built). Bones in the scene, skeletons and clips from glTF, crowds on the GPU, soft changes. An `Animation` part, functions for scripts, and walking and running that fit the speed so that feet do not slide.
2. **Graphs.** States with conditions, blends by one or two values, layers for parts of the body, added poses, clips played over everything once (attacks, waving), events at a time in a clip, movement of the root.
3. **The world touches the body.** Feet on uneven ground, hands at places, looking at something, things held in the hand, and bodies that fall through the physics gem and get up again.
4. **The editor.** Graphs with a live view of what runs, a timeline for clips and events, a preview of a character.
5. **One clip for every body.** Clips move from one skeleton to another with other proportions. Compressed clips. Fewer bones and fewer updates far away.
6. **Choosing by itself.** Motion matching: the next pose is searched in a library of movements by where the character wants to go. Patents have to be checked first.
7. **Faces and control.** Shapes that blend, for faces, and rigs that are animated in the editor.
8. **Films.** A timeline for cameras, characters, sound and effects together.

## Targets

Only targets until a benchmark has measured them.

- 5,000 characters of a crowd with 65 bones: at most 0.3 ms on the CPU and 1.5 ms on the GPU, without drawing. Measured with 52 bones below.
- 100 heroes with a graph, feet on the ground and layers: at most 1 ms on the CPU.
- A tick in which nothing begins or ends allocates nothing.

## Measured

`cargo bench -p ae-gem-animation-client` on an Apple M4 at 2560 × 1440, 2026-12-24. Everybody is in view, has 52 bones and 3,028 triangles, and the times are milliseconds in one frame, the middle of 60. The CPU has one tick and one frame.

| Characters | CPU | Bones on the GPU | Drawing on the GPU |
|---|---|---|---|
| 1,000 standing | 0.02 | 0.11 | 1.4 |
| 1,000 walking | 0.05 | 0.11 | 1.4 |
| 5,000 standing | 0.07 | 0.67 | 6.4 |
| 5,000 walking | 0.20 | 0.67 | 6.5 |
| 10,000 walking | 0.38 | 1.55 | 12.6 |

Drawing is what costs now: a figure that is a few pixels high has as many triangles as a near one. Shapes with fewer triangles far away would help, and come with the asset pipeline.
