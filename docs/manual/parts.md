---
title: "Parts"
description: "Everything that the inspector can set."
generated: true
---

# Parts

What objects are made of, with all their settings. Those of gems are only there if the project has the gem. A part in a scene file has the name in brackets.

- [Shape](#shape)
- [Light](#light)
- [Sun](#sun)
- [Camera](#camera)
- [Body](#body)
- [Character](#character)
- [Collider](#collider)

## Shape

Gives it a form that is seen. (`shape`)

| Setting | What it does | Values | Default |
|---|---|---|---|
| Form | What it looks like. | Box, Ball, Cylinder, Cone, Capsule, Plane, Model | Box |
| Model | A glTF file of the project. Only if Form is Model. | A file: glb, gltf |  |
| Color | The colour of its surface. Only if Form is Box or Ball or Cylinder or Cone or Capsule or Plane. | A colour | 0.8, 0.8, 0.8 |
| Roughness | 0 is a mirror, and 1 is dull. Only if Form is Box or Ball or Cylinder or Cone or Capsule or Plane. | 0 to 1 | 0.6 |
| Metal | 1 for bare metal, 0 for everything else. Only if Form is Box or Ball or Cylinder or Cone or Capsule or Plane. | 0 to 1 | 0 |

## Light

Shines from its place. (`light`)

| Setting | What it does | Values | Default |
|---|---|---|---|
| Shines | To all sides like a lamp, or in a cone like a torch. | All around, In a cone | All around |
| Color | The colour of the light. | A colour | 1, 0.9, 0.76 |
| Strength | How bright it is at a distance of one metre. A lantern has 0.3, a street lamp 2 to 5. | 0 to 10000 | 3 |
| Range | Where the light ends. Lamps with a short range are cheaper. | 0.1 to 10000 m | 20 |
| Radius | The size of what shines. Shine on smooth surfaces gets this wide. | 0.001 to 100 m | 0.1 |
| Bright angle | From the middle of the cone up to where it is fully bright. Only if Shines is In a cone. | 0 to 89 ° | 20 |
| Outer angle | From the middle of the cone up to where it is dark. Only if Shines is In a cone. | 1 to 90 ° | 35 |

## Sun

Lights the whole world, from the direction in which it is turned. (`sun`)

| Setting | What it does | Values | Default |
|---|---|---|---|
| Color | The colour of the sun. A gem with a sky sets it by itself. | A colour | 1, 0.98, 0.94 |
| Strength | With 1, a white surface that faces the sun is white. | 0 to 20 | 1 |
| Sky light | Light that comes from everywhere. | A colour | 0.35, 0.4, 0.46 |

## Camera

Takes the picture of the game. The first one in the scene counts. (`camera`)

| Setting | What it does | Values | Default |
|---|---|---|---|
| Field of view | The angle between the bottom and the top of the picture. | 1 to 170 ° | 45 |
| Near | Anything closer is not drawn. | 0.001 to 100 m | 0.1 |

## Body

Lets it fall, roll and be pushed. (`body`)

| Setting | What it does | Values | Default |
|---|---|---|---|
| Moves | Freely, as gravity and others push it, or only as scripts move it, like a lift. | Freely, By scripts | Freely |
| Mass | How heavy it is, with everything inside of it. Only if Moves is Freely. | 0.001 to 1000000 kg | 1 |
| Gravity | 1 to fall as usual, 0 to float, and less to rise. Only if Moves is Freely. | -10 to 10 | 1 |
| Drag | How quickly it gets slower by itself. Only if Moves is Freely. | 0 to 100 | 0 |
| Spin drag | How quickly it stops turning by itself. Only if Moves is Freely. | 0 to 100 | 0.05 |
| Stays upright | It never falls over, like a person. Only if Moves is Freely. | On or off | Off |
| Very fast | Never passes through other moving things. This costs more. Only if Moves is Freely. | On or off | Off |

## Character

Walks like a person, over steps and slopes. It needs a script that says where to. (`character`)

| Setting | What it does | Values | Default |
|---|---|---|---|
| Step | The highest step that it walks up without a jump. | 0 to 10 m | 0.35 |
| Slope | The steepest ground that it can stand on. | 0 to 89 ° | 50 |
| Quickness | How quickly it reaches its speed on the ground. | 0 to 1000 m/s² | 50 |
| In the air | How quickly it can change its way while it falls or jumps. | 0 to 1000 m/s² | 12 |
| Gravity | 1 to fall as usual, and less to jump further. | 0 to 10 | 1 |
| Strength | How hard it pushes what is in its way. | 0 to 1000000 N | 400 |
| Grace | For how long a jump still works after a ledge, or is kept before landing. | 0 to 1 s | 0.1 |

## Collider

Others cannot pass through it. (`collider`)

| Setting | What it does | Values | Default |
|---|---|---|---|
| Form | Like what is seen, or a simpler form. | Like the shape, Box, Ball, Capsule, Cylinder, Cone, Hull | Like the shape |
| Size | How large the box is, before the scale of the object. Only if Form is Box. | Three numbers | 1, 1, 1 |
| Radius | From its middle to its side, before the scale of the object. Only if Form is Ball or Capsule or Cylinder or Cone. | 0.001 to 1000 m | 0.5 |
| Height | From its bottom to its top, before the scale of the object. Only if Form is Capsule or Cylinder or Cone. | 0.001 to 1000 m | 2 |
| Middle | Where its middle is, seen from the object. | Three numbers | 0, 0, 0 |
| Trigger | Others pass through it, and scripts are told who is in it. | On or off | Off |
| Friction | 0 is ice, and 1 is rubber. | 0 to 10 | 0.5 |
| Bounce | 0 is sand, and 1 never loses speed. | 0 to 1 | 0 |
