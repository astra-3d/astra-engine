---
title: "Parts"
description: "Everything that the inspector can set."
generated: true
---

# Parts

What objects are made of, with all their settings. Those of gems are only there if the project has the gem. A part in a scene file has the name in brackets. Scripts change settings by their keys: `me.set("light", "strength", 5.0)`.

- [Shape](#shape)
- [Light](#light)
- [Sun](#sun)
- [Camera](#camera)
- [Body](#body)
- [Character](#character)
- [Collider](#collider)
- [Joint](#joint)

## Shape

Gives it a form that is seen. (`shape`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Form | `form` | What it looks like. | Box, Ball, Cylinder, Cone, Capsule, Plane, Model | Box |
| Model | `model` | A glTF file of the project. Only if Form is Model. | A file: glb, gltf |  |
| Color | `color` | The colour of its surface. Only if Form is Box or Ball or Cylinder or Cone or Capsule or Plane. | A colour | 0.8, 0.8, 0.8 |
| Roughness | `roughness` | 0 is a mirror, and 1 is dull. Only if Form is Box or Ball or Cylinder or Cone or Capsule or Plane. | 0 to 1 | 0.6 |
| Metal | `metal` | 1 for bare metal, 0 for everything else. Only if Form is Box or Ball or Cylinder or Cone or Capsule or Plane. | 0 to 1 | 0 |

## Light

Shines from its place. (`light`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Shines | `shines` | To all sides like a lamp, or in a cone like a torch. | All around, In a cone | All around |
| Color | `color` | The colour of the light. | A colour | 1, 0.9, 0.76 |
| Strength | `strength` | How bright it is at a distance of one metre. A lantern has 0.3, a street lamp 2 to 5. | 0 to 10000 | 3 |
| Range | `range` | Where the light ends. Lamps with a short range are cheaper. | 0.1 to 10000 m | 20 |
| Radius | `radius` | The size of what shines. Shine on smooth surfaces gets this wide. | 0.001 to 100 m | 0.1 |
| Bright angle | `inner` | From the middle of the cone up to where it is fully bright. Only if Shines is In a cone. | 0 to 89 ° | 20 |
| Outer angle | `outer` | From the middle of the cone up to where it is dark. Only if Shines is In a cone. | 1 to 90 ° | 35 |

## Sun

Lights the whole world, from the direction in which it is turned. (`sun`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Color | `color` | The colour of the sun. A gem with a sky sets it by itself. | A colour | 1, 0.98, 0.94 |
| Strength | `strength` | With 1, a white surface that faces the sun is white. | 0 to 20 | 1 |
| Sky light | `sky` | Light that comes from everywhere. | A colour | 0.35, 0.4, 0.46 |

## Camera

Takes the picture of the game. The first one in the scene counts. (`camera`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Field of view | `view` | The angle between the bottom and the top of the picture. | 1 to 170 ° | 45 |
| Near | `near` | Anything closer is not drawn. | 0.001 to 100 m | 0.1 |

## Body

Lets it fall, roll and be pushed. (`body`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Moves | `moves` | Freely, as gravity and others push it, or only as scripts move it, like a lift. | Freely, By scripts | Freely |
| Mass | `mass` | How heavy it is, with everything inside of it. Only if Moves is Freely. | 0.001 to 1000000 kg | 1 |
| Gravity | `gravity` | 1 to fall as usual, 0 to float, and less to rise. Only if Moves is Freely. | -10 to 10 | 1 |
| Drag | `drag` | How quickly it gets slower by itself. Only if Moves is Freely. | 0 to 100 | 0 |
| Spin drag | `spin_drag` | How quickly it stops turning by itself. Only if Moves is Freely. | 0 to 100 | 0.05 |
| Stays upright | `upright` | It never falls over, like a person. Only if Moves is Freely. | On or off | Off |
| Very fast | `bullet` | Never passes through other moving things. This costs more. Only if Moves is Freely. | On or off | Off |

## Character

Walks like a person, over steps and slopes. It needs a script that says where to. (`character`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Step | `step` | The highest step that it walks up without a jump. | 0 to 10 m | 0.35 |
| Slope | `slope` | The steepest ground that it can stand on. | 0 to 89 ° | 50 |
| Quickness | `quickness` | How quickly it reaches its speed on the ground. | 0 to 1000 m/s² | 50 |
| In the air | `air` | How quickly it can change its way while it falls or jumps. | 0 to 1000 m/s² | 12 |
| Gravity | `gravity` | 1 to fall as usual, and less to jump further. | 0 to 10 | 1 |
| Strength | `strength` | How hard it pushes what is in its way. | 0 to 1000000 N | 400 |
| Grace | `grace` | For how long a jump still works after a ledge, or is kept before landing. | 0 to 1 s | 0.1 |

## Collider

Others cannot pass through it. (`collider`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Form | `form` | Like what is seen, or a simpler form. | Like the shape, Box, Ball, Capsule, Cylinder, Cone, Hull | Like the shape |
| Size | `size` | How large the box is, before the scale of the object. Only if Form is Box. | Three numbers | 1, 1, 1 |
| Radius | `radius` | From its middle to its side, before the scale of the object. Only if Form is Ball or Capsule or Cylinder or Cone. | 0.001 to 1000 m | 0.5 |
| Height | `height` | From its bottom to its top, before the scale of the object. Only if Form is Capsule or Cylinder or Cone. | 0.001 to 1000 m | 2 |
| Middle | `middle` | Where its middle is, seen from the object. | Three numbers | 0, 0, 0 |
| Trigger | `trigger` | Others pass through it, and scripts are told who is in it. | On or off | Off |
| Friction | `friction` | 0 is ice, and 1 is rubber. | 0 to 10 | 0.5 |
| Bounce | `bounce` | 0 is sand, and 1 never loses speed. | 0 to 1 | 0 |

## Joint

Holds its body, or the one that it is inside of, to another object. (`joint`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Kind | `link` | Hinge for doors and wheels, ball for chains, slider for drawers. A rope only holds back, and a spring pulls and pushes. | Hinge, Ball, Slider, Fixed, Rope, Spring | Hinge |
| Held by | `to` | The object that holds it. Without one, it is held by the world. | An object | None |
| Place | `place` | Where it is held, seen from the object, before its scale. | Three numbers | 0, 0, 0 |
| Other end | `there` | Seen from what holds it, before its scale. Without an object, seen from the place. Only if Kind is Rope or Spring. | Three numbers | 0, 0, 0 |
| Axis | `axis` | What it turns around or slides along, seen from the object. Only if Kind is Hinge or Slider. | Three numbers | 0, 1, 0 |
| Turns from | `turn_from` | How far it turns with the clock. All the way with -180 and 180. Only if Kind is Hinge. | -180 to 180 ° | -180 |
| Turns to | `turn_to` | How far it turns against the clock. Only if Kind is Hinge. | -180 to 180 ° | 180 |
| Slides from | `slide_from` | How far it goes against the axis. Only if Kind is Slider. | -10000 to 10000 m | 0 |
| Slides to | `slide_to` | How far it goes along the axis. Only if Kind is Slider. | -10000 to 10000 m | 1 |
| Motor | `turn_speed` | How fast its motor turns it. The motor needs a strength too. Only if Kind is Hinge. | -100000 to 100000 °/s | 0 |
| Motor | `slide_speed` | How fast its motor moves it. The motor needs a strength too. Only if Kind is Slider. | -1000 to 1000 m/s | 0 |
| Strength | `force` | The most that its motor can do, in N or N·m. Without a speed, it is a brake. Only if Kind is Hinge or Slider. | 0 to 10000000 | 0 |
| Length | `length` | 0 for as long as it is in the scene. Only if Kind is Rope or Spring. | 0 to 10000 m | 0 |
| Stiffness | `stiffness` | How hard the spring pulls for each metre. Only if Kind is Spring. | 0 to 10000000 N/m | 100 |
| Damping | `damping` | How quickly it stops to swing. Only if Kind is Spring. | 0 to 1000000 | 5 |
| Collide | `collides` | The two still collide with each other. Things without a body always do. | On or off | Off |
| Breaks at | `strength` | How hard something has to pull to break it. 0 for never. | 0 to 1000000000 N | 0 |
