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
- [Tags](#tags)
- [Held](#held)
- [Animation](#animation)
- [Hair, tail, cape](#hair, tail, cape)
- [Sound](#sound)
- [Film](#film)
- [Material](#material)
- [Paint](#paint)
- [Glow](#glow)
- [Body](#body)
- [Character](#character)
- [Collider](#collider)
- [Joint](#joint)
- [Passage](#passage)
- [Flyer](#flyer)
- [Area](#area)
- [Traveller](#traveller)
- [Stress](#stress)
- [Director](#director)
- [Danger](#danger)
- [Relations](#relations)
- [Something to use](#something to use)
- [Side](#side)
- [Squad](#squad)
- [Senses](#senses)
- [Behaviour](#behaviour)
- [Place on the screen](#place on the screen)
- [Panel](#panel)
- [Text](#text)
- [Button](#button)
- [Bar](#bar)
- [Slider](#slider)
- [Switch](#switch)
- [Text field](#text field)
- [Picture](#picture)
- [Effect](#effect)

## Shape

Gives it a form that is seen. (`shape`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Form | `form` | What it looks like. | Box, Ball, Cylinder, Cone, Capsule, Plane, Model | Box |
| Model | `model` | A glTF file of the project. Only if Form is Model. | A file: glb, gltf |  |
| LOD | `lod` | What is drawn when it is small in the picture. Automatic takes the LODs in the file, and if it has none, the engine makes them. Regolith has no LODs: triangles become fewer one by one, so that nobody sees a change. It is for rocks, buildings, trees and other things with very many triangles, not for models with bones. Off always draws all triangles. Only if Form is Model. | Automatic, From the model, Made by the engine, Regolith, Off | Automatic |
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

## Tags

Words by which others find it. (`tags`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Tags | `tags` | Words such as "enemy" or "can burn". Scripts find everything with a word. | A list |  |

## Held

Goes where a hand goes, or another joint of the character that it is inside of. Put it to its place while the character stands as in its file. (`held`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Held by | `joint` | A joint of the skeleton, by its name or by what it is: left hand, right hand, head, chest, hips and others. | Text | right hand |

## Animation

Lets a model with bones move. The model is that of its shape. (`animation`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Does | `does` | It stands, walks and runs by how fast it goes, so that its feet do not slide. Or it does one movement again and again. Or a graph says what it does when, which suits heroes and important enemies. | To how fast it goes, One movement, What a graph says | To how fast it goes |
| Graph | `graph` | A file of the project with states, the ways between them, and layers for parts of the body. Only if Does is What a graph says. | A file: agraph |  |
| Feet on the ground | `feet` | The feet follow steps and slopes. It needs a model with two legs. Only if Does is What a graph says. | On or off | On |
| Movement | `motion` | Its name in the file of the model. If it is empty, it is the first one. Only if Does is One movement. | Text |  |
| Speed | `speed` | 2 is twice as fast, and less than 0 is backwards. Only if Does is One movement. | -10 to 10 | 1 |
| Standing | `idle` | The name of the movement in the file of the model. Only if Does is To how fast it goes. | Text | Idle |
| Walking | `walk` | The name of the movement in the file of the model. Only if Does is To how fast it goes. | Text | Walk |
| Running | `run` | The name of the movement in the file of the model. Only if Does is To how fast it goes. | Text | Run |
| Eyes blink | `blinks` | Every few seconds, by themselves. Only for models with shapes that close the eyes, such as eyeBlinkLeft. | On or off | On |
| More movements | `more` | Files with movements: clips that were made in the editor, and models that were made for somebody else. People can do the movements of all other people, however tall they are and whatever their joints are called. | A list |  |

## Hair, tail, cape

Lets parts of a model swing that hang on it, by themselves. It needs the part "Animation" and joints for what swings. (`swings`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Joints | `joints` | Where it begins, such as Tail1. All that hangs on it swings too. Several names have commas between them. If it is empty, everything swings that is called hair, tail, ear, cape, skirt and the like. | Text |  |
| Firm | `firm` | How much it holds its form: 0 is a chain, and 1 is a stiff ear. | 0 to 1 | 0.4 |
| Calm | `calm` | How soon it comes to rest. | 0 to 1 | 0.45 |
| Heavy | `heavy` | How much it hangs down. 1 is as on earth. | 0 to 4 | 1 |
| Air | `air` | How much air and wind take it along. | 0 to 10 | 1 |
| Bends | `bends` | How far all joints together may bend away from the movement. | 1 to 175 ° | 80 |
| Others | `more` | What swings in another way, such as a cape beside hair. | A list |  |

## Sound

Something that is heard, at its place or everywhere. (`sound`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| File | `file` | What is heard. | A file: wav, ogg, flac, mp3 |  |
| Volume | `volume` | 1 is as loud as the file. | 0 to 4 | 1 |
| Speed | `speed` | 2 is twice as fast, and higher. | 0.05 to 8 | 1 |
| Again and again | `loops` | It begins again at its end. | On or off | On |
| At once | `starts` | It begins with the game. Otherwise a script says when. | On or off | On |
| Group | `mix` | Sounds of a group get louder and quieter together. Effects and voices wait while the game is paused. | Effects, Voices, Music, Interface | Effects |
| Heard | `heard` | At its place in the world, or everywhere, like music. | At its place, Everywhere | At its place |
| Loudest within | `near` | Nearer than this it does not get louder. Only if Heard is At its place. | 0.01 to 10000 m | 2 |
| Heard up to | `reach` | From further away it is not heard. Only if Heard is At its place. | 0.1 to 100000 m | 30 |

## Film

Plays a film: cameras, characters, sounds and effects on one timeline. (`film`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| File | `file` | The film. Double click on it in the files to change it. | A file: afilm |  |
| At once | `starts` | It begins with the game. Otherwise a script says when. | On or off | On |

## Material

What its surface looks like, made of nodes. (`material`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| File | `file` | The material for all of it. Without one, only the parts below change. | A file: amaterial |  |
| Single parts | `parts` | Materials for the parts of a model, in their order. An empty one is as above. | A list |  |

## Paint

What brushes have put on it. Its material sees that with the node Paint. (`paint`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| File | `file` | Where the paint is kept. The panel Paint makes one with the first stroke. | A file: apaint |  |
| Finest | `cell` | How small the smallest spot can be, in metres, for a new file. Smaller ones take much more memory. | 0.002 to 10 m | 0.05 |

## Glow

Bright things have a soft glow, in the whole picture. (`glow`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Strength | `strength` | How much of the light is scattered. 0.05 is a good camera, and 0.2 is a dream. | 0 to 1 | 0.05 |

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
| Crouches | `crouch` | How high it is while it crouches: 0.6 is a bit more than half of its height. | 0.1 to 1 | 0.6 |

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
| Kind | `link` | Hinge for doors and wheels, ball for chains, socket for shoulders, slider for drawers. A rope only holds back, and a spring pulls and pushes. | Hinge, Ball, Socket, Slider, Fixed, Rope, Spring | Hinge |
| Held by | `to` | The object that holds it. Without one, it is held by the world. | An object | None |
| Place | `place` | Where it is held, seen from the object, before its scale. | Three numbers | 0, 0, 0 |
| Other end | `there` | Seen from what holds it, before its scale. Without an object, seen from the place. Only if Kind is Rope or Spring. | Three numbers | 0, 0, 0 |
| Axis | `axis` | What it turns around or slides along, seen from the object. Only if Kind is Hinge or Socket or Slider. | Three numbers | 0, 1, 0 |
| Leans | `swing` | How far the axis can lean to each side. Only if Kind is Socket. | 0 to 180 ° | 60 |
| Twists | `twist` | How far it can turn around the axis to each side. Only if Kind is Socket. | 0 to 180 ° | 30 |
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

## Passage

A way that characters take with a jump, on a ladder, through a door or with a lift. (`passage`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| How | `how` | Jump over a gap, drop from an edge, climb a ladder, go through a door, or take a lift. | Jump, Drop, Climb, Door, Lift | Jump |
| To | `to` | Where it ends, seen from the object. Both ends are on the ground, where one can stand. | Three numbers | 0, 0, -2 |
| Door or lift | `object` | The object that opens or comes. Its script is told who waits. Only if How is Door or Lift. | An object | None |
| Both ways | `both` | One can go back too. Only if How is Jump or Climb or Door or Lift. | On or off | On |
| Open | `open` | Turn it off for something that is locked, so that they find another way. | On or off | On |
| Longer | `cost` | How much longer it seems than it is. With more, other ways are taken first. | 0 to 100000 m | 0 |

## Flyer

Finds its way through the air, such as a bird or a drone. Scripts and behaviours send it. (`flyer`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Quickness | `quick` | How quickly it changes its speed. | 0.1 to 1000 m/s² | 14 |
| Turns | `turns` | How quickly it turns to where it flies. With 0, scripts turn it. | 0 to 3600 ° in a second | 300 |

## Area

A box around which characters go if they can, such as mud, fire or a street. (`area`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Size | `size` | The feet have to be in it. | Three numbers | 4, 2, 4 |
| Is | `who` | Slow or dangerous, so that they go around it if that is not too far, or closed. | Avoided, Closed | Avoided |
| Longer | `cost` | With 3, they go up to three times as far around it. Only if Is is Avoided. | 1 to 1000 × | 3 |

## Traveller

What a character can do on its way. Without it, it can do everything. (`traveller`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Jumps | `jumps` | Over gaps and from edges. | On or off | On |
| Climbs | `climbs` | On ladders. | On or off | On |
| Opens doors | `opens` | Or it needs another way. | On or off | On |
| Takes lifts | `rides` | And ferries. | On or off | On |
| Careful | `careful` | Goes around areas that are avoided. Nobody goes into closed ones. | On or off | On |
| Jumps far | `far` | Over gaps and low walls that it finds by itself. With 0 it only takes passages. | 0 to 6 m | 0 |
| Jumps high | `high` | How high something is at most onto which or over which it jumps by itself. | 0 to 6 m | 1 |
| Drops | `deep` | How deep it jumps down by itself. With 0 it only takes passages. | 0 to 25 m | 0 |

## Stress

Tells a director how hard-pressed a player is, by who is after them. (`stress`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|

## Director

Lets the tension rise and gives rests. A script asks it how many enemies may come. (`director`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Enemies | `side` | The side of those that it counts. | Text | Monsters |
| At most | `most` | How many enemies there are at a time. For good players up to twice as many. | 0 to 10000 | 12 |
| Rises | `rise` | How long it takes until all of them may come. | 1 to 3600 s | 40 |
| Rests | `rest` | For how long nobody new comes after the players had enough. | 0 to 3600 s | 15 |
| Enough | `enough` | How much stress is enough: 1 is all that somebody can have. | 0.05 to 1 | 0.8 |
| Adapts | `adapts` | It gets harder for good players, and easier for others. | On or off | On |

## Danger

Characters that see it run away from it, and nobody takes cover near it. (`danger`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Reaches | `reach` | How far around it nobody wants to be. | 0 to 1000 m | 5 |
| Lasts | `seconds` | How long it is dangerous, or 0 for always. | 0 to 3600 s | 0 |

## Relations

Says which sides are friends or leave each other alone. One object of the scene has it. (`relations`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Pairs | `pairs` | Sides that are not here are enemies. | A list |  |

## Something to use

Behaviours and scripts find it by what it is for, and each user has a place of their own. (`usable`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| For | `for` | What one can do with it, such as sit. Several words have commas between them. | Text | sit |
| Places | `spots` | Each is for one at a time. Without any, one can use it from where it is. | A list |  |
| Movement | `movement` | What the model of somebody does here, such as Sitting_Idle_Loop, or nothing. | Text |  |
| Rests | `rests` | How long nobody can have a place again after somebody has left it. | 0 to 3600 s | 0 |

## Side

Says who are its friends. Those with senses notice whoever is on another side. (`side`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Side | `name` | Whoever has the same word here is a friend, and all others are enemies. | Text | Monsters |
| Visible | `visible` | How well others see it: 1 as usual, less for somebody who hides, and 0 never. | 0 to 1 | 1 |

## Squad

Lets characters work together: they share what they see, and take turns. (`squad`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Squad | `name` | Whoever has the same word here works together. | Text | Guards |
| Voice | `voice` | How far they tell each other whom they see. | 0 to 10000 m | 40 |

## Senses

Lets it see, hear and remember others. Scripts ask what it knows. (`senses`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Sees | `sight` | How far it sees. Walls are in the way. | 0 to 1000 m | 20 |
| Angle | `angle` | How wide it sees, from the left to the right. | 0 to 360 ° | 110 |
| Feels | `near` | Whoever comes this near is noticed at once, from behind too. | 0 to 100 m | 1.5 |
| Eyes | `eyes` | How high its eyes are above its middle. | -100 to 100 m | 0.7 |
| Doubts | `doubt` | How long it looks until it is sure. Far away it takes up to three times as long. | 0 to 60 s | 0.4 |
| Hears | `hearing` | 1 as usual, 0 for nothing. | 0 to 10 | 1 |
| Remembers | `memory` | For how long it knows where somebody was whom it no longer sees. | 0 to 3600 s | 10 |

## Behaviour

It does what a drawing with states says. That is for characters, and as good for doors, quests and rounds. (`behaviour`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| File | `file` | A file of the project with states, and the ways between them. | A file: abehaviour |  |
| Values | `values` | What is different for this object, such as where it walks. | A list |  |

## Place on the screen

Where a part of the interface is. (`place`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Where | `on` | On the screen, or over the place of its object in the world, like a name. | On the screen, Over its object | On the screen |
| Side | `at` | The side of the screen, or of the panel that it is in, to which it is put. Only if Where is On the screen. | Top left, Top, Top right, Left, Middle, Right, Bottom left, Bottom, Bottom right | Top left |
| Across | `x` | How far it is moved inwards from that side. A screen is 1080 high. | -4000 to 4000 | 0 |
| Down | `y` | How far it is moved inwards from the top or the bottom. | -4000 to 4000 | 0 |
| Width | `width` | 0 is as wide as what is in it. | 0 to 4000 | 0 |
| Height | `height` | 0 is as high as what is in it. | 0 to 4000 | 0 |
| Fills | `fills` | It takes all the room of the screen, or of its panel. | Nothing, The width, The height, Everything | Nothing |
| Seen up to | `reach` | From further away it is not shown. Only if Where is Over its object. | 0 to 10000 m | 30 |
| Layer | `layer` | What has a higher number is in front. | -1000 to 1000 | 0 |
| Hidden at first | `hidden` | The game begins without it, until a script shows it. In the editor it is only seen while it or something inside of it is selected. | On or off | Off |

## Panel

An area behind other things, which puts them in order. (`panel`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Color | `color` | Its colour. | A colour | 0.055, 0.07, 0.09 |
| Opacity | `opacity` | 0 is not seen at all, and 1 hides what is behind it. | 0 to 1 | 0.82 |
| Round | `round` | The radius of its corners. | 0 to 4000 | 18 |
| Line | `border` | The width of a line around it. | 0 to 4000 | 0 |
| Color of the line | `border_color` | The colour of the line around it. | A colour | 0.35, 0.4, 0.47 |
| Inside | `inside` | How the things in it are arranged. | In a column, In a row, Freely | In a column |
| Gap | `gap` | The room between them. Only if Inside is In a column or In a row. | 0 to 4000 | 14 |
| Padding | `padding` | The room between them and its sides. | 0 to 4000 | 24 |
| Stops clicks | `stops` | Clicks on it do not reach the game behind it. | On or off | On |
| Scrolls | `scrolls` | What does not fit is reached with the wheel. Give it a height, or it is as high as the screen allows. Only if Inside is In a column or In a row. | On or off | Off |

## Text

Words and numbers, on the screen or over things. (`text`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Text | `text` | What it says. \n begins a new line. | Text | Text |
| Size | `size` | How large the letters are. | 0 to 4000 | 32 |
| Color | `color` | The colour of the letters. | A colour | 1, 1, 1 |
| Opacity | `opacity` | 0 is not seen at all. | 0 to 1 | 1 |
| Bold | `bold` | Thicker letters. | On or off | On |
| Lines | `align` | Where the lines are if there is more room. | Left, In the middle, Right | Left |
| Shadow | `shadow` | Makes it readable over anything. | On or off | On |
| Font | `font` | A font of the project. Without one it is Inter. | A file: ttf, otf |  |

## Button

Something to click on. Scripts hear about it in on_click. (`button`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Text | `text` | What it says. | Text | Button |
| Size | `size` | How large the letters are. | 0 to 4000 | 28 |
| Color of the text | `ink` | The colour of the letters. | A colour | 1, 1, 1 |
| Color | `color` | The colour of the button. | A colour | 0.16, 0.44, 0.92 |
| Round | `round` | The radius of its corners. | 0 to 4000 | 12 |
| Off | `off` | It cannot be clicked for now. | On or off | Off |

## Bar

How much there is of something, such as health. (`bar`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Value | `value` | How much there is. | 0 to 1000000 | 70 |
| Most | `most` | How much there can be. | 0.001 to 1000000 | 100 |
| Color | `color` | The colour of what there is. | A colour | 0.3, 0.82, 0.42 |
| Color behind | `back` | The colour of what is missing. | A colour | 0.055, 0.07, 0.09 |
| Round | `round` | The radius of its corners. | 0 to 4000 | 100 |

## Slider

A number that the player sets. Scripts hear about it in on_change. (`slider`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Value | `value` | What it is set to. | -1000000 to 1000000 | 0.5 |
| Least | `least` | At its left end. | -1000000 to 1000000 | 0 |
| Most | `most` | At its right end. | -1000000 to 1000000 | 1 |
| Step | `step` | 0 is without steps. | 0 to 1000000 | 0 |
| Color | `color` | The colour of its filled side. | A colour | 0.16, 0.44, 0.92 |

## Switch

Something to turn on and off. Scripts hear about it in on_change. (`switch`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| On | `on` | Whether it is on. | On or off | Off |
| Text | `text` | What it says beside it. | Text | Switch |
| Size | `size` | How large the letters are. | 0 to 4000 | 28 |
| Color of the text | `ink` | The colour of the letters. | A colour | 1, 1, 1 |
| Color | `color` | Its colour while it is on. | A colour | 0.16, 0.44, 0.92 |

## Text field

A line that the player writes. Scripts hear about it in on_write and on_enter. (`field`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| Text | `text` | What is written in it. | Text |  |
| Hint | `hint` | Shown while nothing is written. | Text | Write here |
| Size | `size` | How large the letters are. | 0 to 4000 | 28 |
| Color of the text | `ink` | The colour of the letters. | A colour | 1, 1, 1 |
| Color | `color` | The colour behind them. | A colour | 0.13, 0.16, 0.2 |
| Round | `round` | The radius of its corners. | 0 to 4000 | 12 |
| Letters | `most` | How many there is room for. 0 is without an end. | 0 to 10000 | 0 |
| Off | `off` | Nothing can be written for now. | On or off | Off |

## Picture

A picture from a file, such as an icon. (`picture`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| File | `file` | The picture. | A file: png, jpg, jpeg |  |
| Round | `round` | The radius of its corners. | 0 to 4000 | 0 |

## Effect

Fire, sparks, smoke or lightning at its place. (`effect`)

| Setting | Key | What it does | Values | Default |
|---|---|---|---|---|
| File | `file` | An effect that was made with Astra VFX. | A file: avfx |  |
| At once | `starts` | It begins with the game. Otherwise a script says when. | On or off | On |
| Size | `size` | How large its particles are. 1 is as in the file. | 0.01 to 16 | 1 |
| Brightness | `strength` | 1 is as in the file. | 0 to 8 | 1 |
| Colour | `color` | The colours of the file are multiplied with it. | A colour | 1, 1, 1 |
