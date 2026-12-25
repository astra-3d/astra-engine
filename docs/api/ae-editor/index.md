---
title: "ae-editor"
description: "The Astra Engine editor, as a library that projects build with their own gems."
source: "crates/ae-editor"
generated: true
---

# ae-editor

The editor of Astra Engine, as a library that each project builds with its own gems.

## Owns

The editor's window: the scene and the game, the objects and their parts, the files of the
project and the console. It is built with the Astra GUI framework.

## Does not own

Widgets, which are Astra's. If something is hard to express with its public API, fix it in
Astra. Scene files and what becomes of them, which are
`ae-scene`'s.

## Use

```rust
use astra_engine_client::prelude::*;
use ae_editor::Project;

// Everything of the game but its window, which the editor has.
fn game() -> App {
    App::new()
}

ae_editor::run(Project::new(".", game), None, Default::default())?;
```

## How it works

The scene that is edited is a [`SceneFile`](../ae-scene/scenefile.md). One [`App`](../ae-app/app.md) shows it, and runs nothing but
drawing. Another one is made when somebody presses play, runs the whole game, and is thrown
away afterwards, so a game can never damage a scene.

## Structs

| Name | What it is |
|---|---|
| [`Desk`](desk.md) | What a panel can ask the editor, and tell it. |
| [`Eye`](eye.md) | Where the scene is looked at from. |
| [`Handles`](handles.md) | Arrows or rings around a place of a scene. |
| [`Icon`](icon.md) | An icon of Phosphor, in two tones: a faint body and lines. |
| [`IconText`](icontext.md) | The laid-out icon, kept from frame to frame. |
| [`Item`](item.md) | Something on a [`Line`](line.md). |
| [`Lens`](lens.md) | How a scene is seen in a part of the window. |
| [`Line`](line.md) | A line of the timeline. |
| [`Opened`](opened.md) | The file that is open in a [`Panel`](panel.md). |
| [`Panel`](panel.md) | A panel of the window that is not the editor's own, see [`Project::panel`](project.md#panel). |
| [`Preview`](preview.md) | A small game of its own in a panel, such as a character that shows a movement. |
| [`Project`](project.md) | A game that is edited. |
| [`Pull`](pull.md) | A handle that is pulled. |
| [`Sheet`](sheet.md) | What a timeline shows and what is chosen on it. |
| [`Shown`](shown.md) | What a [`screenshot`](index.md#screenshot) shows. |
| [`Source`](source.md) | How the program with the editor was built, so that it can be built again. |
| [`Touch`](touch.md) | Where something that is [`Held`](held.md) touches the scene. |
| [`Writer`](writer.md) | Saves one thing after the other in a thread, so that two never write the same file. |

## Enums

| Name | What it is |
|---|---|
| [`Act`](act.md) | What somebody does on the timeline. |
| [`Form`](form.md) | How a key looks. |
| [`Grip`](grip.md) | One of the [`Handles`](handles.md). |
| [`Pulled`](pulled.md) | What pulling has done since its beginning. |

## Traits

| Name | What it is |
|---|---|
| [`Held`](held.md) | Something that works on the scene where the pointer goes, in place of selecting. |
| [`Pictured`](pictured.md) | Puts an icon before the name of an entry of a menu. |
| [`Saved`](saved.md) | Something that is a file of text. |

## Macros

### source

How the program that this is written in was built. For
[`Project::scripts`](project.md#scripts).

## Functions

### bar

```rust
fn bar(
    open: Element,
    path: impl Fn() -> Option<String> + 'static,
    hint: &'static str,
    groups: Vec<Vec<Element>>,
    wrong: impl Fn() -> Option<String> + 'static,
) -> Element
```

The bar at the top of a panel with a file, for [`Opened::element`](opened.md#element): a
button to open files, the name of the one that is open, and groups of other buttons. Those are
only there while a file is open. `wrong` is said behind them.

**Parameters**

- `open`: `Element`
- `path`: `impl Fn() -> Option<String> + 'static`
- `hint`: `&'static str`
- `groups`: `Vec<Vec<Element>>`
- `wrong`: `impl Fn() -> Option<String> + 'static`

**Returns** `Element`

### button

```rust
fn button(
    icon: Icon,
    name: &'static str,
    act: impl FnMut(&mut EventCx<'_>) + 'static,
) -> Element
```

A button with an icon of the library.

**Parameters**

- `icon`: [`Icon`](icon.md)
- `name`: `&'static str`
- `act`: `impl FnMut(&mut EventCx<'_>) + 'static`

**Returns** `Element`

### changing

```rust
fn changing(
    icon: impl Fn() -> (Icon, bool) + 'static,
    name: &'static str,
    act: impl FnMut(&mut EventCx<'_>) + 'static,
) -> Element
```

A button with an icon that can change, and that shines while something is on.

**Parameters**

- `icon`: [`impl Fn() -> (Icon, bool) + 'static`](icon.md)
- `name`: `&'static str`
- `act`: `impl FnMut(&mut EventCx<'_>) + 'static`

**Returns** `Element`

### choice

```rust
fn choice(name: &'static str, names: &[&str], index: Signal<usize>) -> Element
```

A field that shows one of several names and opens a menu with all of them.

**Parameters**

- `name`: `&'static str`
- `names`: `&[&str]`
- `index`: `Signal<usize>`

**Returns** `Element`

### color_field

```rust
fn color_field(
    name: impl Into<String>,
    color: impl Fn() -> Color + 'static,
    put: impl Fn(Color) + 'static,
    swatches: impl Fn() -> Vec<Color> + 'static,
    rest: impl Fn() + 'static,
) -> Element
```

A field for a colour, which opens the colour popup. `swatches` are the colours that are offered
there, and `rest` is called before and after each pull at the colour.

**Parameters**

- `name`: `impl Into<String>`
- `color`: `impl Fn() -> Color + 'static`
- `put`: `impl Fn(Color) + 'static`
- `swatches`: `impl Fn() -> Vec<Color> + 'static`
- `rest`: `impl Fn() + 'static`

**Returns** `Element`

### colored

```rust
fn colored(
    icon: impl Fn() -> (Icon, Option<Color>) + 'static,
    name: &'static str,
    act: impl FnMut(&mut EventCx<'_>) + 'static,
) -> Element
```

A button with an icon that can change, sometimes in a colour of its own.

**Parameters**

- `icon`: [`impl Fn() -> (Icon, Option<Color>) + 'static`](icon.md)
- `name`: `&'static str`
- `act`: `impl FnMut(&mut EventCx<'_>) + 'static`

**Returns** `Element`

### drawn

```rust
fn drawn(
    name: &'static str,
    size: [f32; 2],
    act: impl FnMut(&mut EventCx<'_>) + 'static,
    draw: impl FnMut(&mut PaintCx<'_>, Rect, Color) + 'static,
) -> Element
```

A button that draws itself.

**Parameters**

- `name`: `&'static str`
- `size`: `[f32; 2]`
- `act`: `impl FnMut(&mut EventCx<'_>) + 'static`
- `draw`: `impl FnMut(&mut PaintCx<'_>, Rect, Color) + 'static`

**Returns** `Element`

### far

```rust
fn far(line: &[Point], p: Point) -> f32
```

How far a place of the window is from a line of several points.

**Parameters**

- `line`: `&[Point]`
- `p`: `Point`

**Returns** `f32`

### fonts

```rust
fn fonts() -> FontSystem
```

The fonts of the window.

**Returns** `FontSystem`

### found

```rust
fn found(
    cx: &mut PaintCx<'_>,
    cache: &mut TextCache,
    (text, search): (&str, &str),
    [left, right]: [f32; 2],
    middle: f32,
    ink: Color,
) -> f32
```

The same, with a mark behind what a search has found. It is searched in small letters.

**Parameters**

- `cx`: `&mut PaintCx<'_>`
- `cache`: `&mut TextCache`
- `(text, search)`: `(&str, &str)`
- `[left, right]`: `[f32; 2]`
- `middle`: `f32`
- `ink`: `Color`

**Returns** `f32`

### ground

```rust
fn ground(cx: &mut PaintCx<'_>, row: Rect, selected: bool, near: bool)
```

The ground of a row that is selected or under the pointer.

**Parameters**

- `cx`: `&mut PaintCx<'_>`
- `row`: `Rect`
- `selected`: `bool`
- `near`: `bool`

### head

```rust
fn head(
    says: impl Fn() -> (String, Color) + 'static,
    buttons: impl IntoIterator<Item = Element>,
) -> Element
```

A heading that can change, with buttons at its end.

**Parameters**

- `says`: `impl Fn() -> (String, Color) + 'static`
- `buttons`: `impl IntoIterator<Item = Element>`

**Returns** `Element`

### hex

```rust
const fn hex(color: u32) -> Color
```

A colour of the form 0xRRGGBB.

**Parameters**

- `color`: `u32`

**Returns** `Color`

### line

```rust
fn line(
    cx: &mut PaintCx<'_>,
    cache: &mut TextCache,
    text: &str,
    room: [f32; 2],
    middle: f32,
    ink: Color,
) -> f32
```

A line of text in the middle of a row, cut off where the room ends. Says where it ends.

**Parameters**

- `cx`: `&mut PaintCx<'_>`
- `cache`: `&mut TextCache`
- `text`: `&str`
- `room`: `[f32; 2]`
- `middle`: `f32`
- `ink`: `Color`

**Returns** `f32`

### named

```rust
fn named(name: &str, field: Option<Element>) -> Option<Element>
```

One field with a name.

**Parameters**

- `name`: `&str`
- `field`: `Option<Element>`

**Returns** `Option<Element>`

### over

```rust
fn over(all: impl IntoIterator<Item = Element>) -> Element
```

Things that lie over each other in the same place, the last one on top.

**Parameters**

- `all`: `impl IntoIterator<Item = Element>`

**Returns** `Element`

### part

```rust
fn part(key: &str) -> (Icon, Color)
```

The icon of a kind of part and its colour.

**Parameters**

- `key`: `&str`

**Returns** [`(Icon, Color)`](icon.md)

### plain

```rust
fn plain(child: Element) -> Element
```

The ground of a panel, with something on it.

**Parameters**

- `child`: `Element`

**Returns** `Element`

### read_window

```rust
fn read_window(project: &Project, shown: &Shown) -> Result<Vec<String>, Box<dyn Error>>
```

What a screen reader says in the window after some clicks, for tests of panels. Nothing is
drawn, so it needs no GPU, and 3D views stay empty.

#### Errors

Fails if the scene cannot be read, or something is asked for that is not there.

**Parameters**

- `project`: [`&Project`](project.md)
- `shown`: [`&Shown`](shown.md)

**Returns** `Result<Vec<String>, Box<dyn Error>>`

### row

```rust
fn row(name: impl Into<String>, fields: Vec<(f32, Element)>) -> Element
```

Fields beside each other. A width is a share of the room, or pixels if it is less than 0.

**Parameters**

- `name`: `impl Into<String>`
- `fields`: `Vec<(f32, Element)>`

**Returns** `Element`

### run

```rust
fn run(
    project: Project,
    scene: Option<&Path>,
    options: AppOptions,
) -> Result<RunReport, Box<dyn Error>>
```

Opens the editor and runs until its window is closed. It begins with a scene, with what was
not saved the last time, or with a new one.

`options` controls the run itself, such as its length in a smoke test. Its window and looks
are the editor's own. Must be called from the main thread.

#### Errors

Fails if the scene cannot be read, the window or the GPU cannot be set up, or the GPU fails
while running.

**Parameters**

- `project`: [`Project`](project.md)
- `scene`: `Option<&Path>`
- `options`: `AppOptions`

**Returns** `Result<RunReport, Box<dyn Error>>`

### screenshot

```rust
fn screenshot(
    project: &Project,
    shown: &Shown,
    path: &Path,
    [width, height]: [u32; 2],
) -> Result<(), Box<dyn Error>>
```

Draws the editor into a PNG file, without a window.

#### Errors

Fails if the scene cannot be read, something is asked for that is not there, there is no
GPU that can do it, or the file cannot be written.

**Parameters**

- `project`: [`&Project`](project.md)
- `shown`: [`&Shown`](shown.md)
- `path`: `&Path`
- `[width, height]`: `[u32; 2]`

**Returns** `Result<(), Box<dyn Error>>`

### search

```rust
fn search(text: Signal<String>, hint: &'static str, name: &'static str) -> Element
```

A field to search in a panel. Like the icons beside it, it has no box of its own: a
magnifier, the text, and a cross to be rid of it.

**Parameters**

- `text`: `Signal<String>`
- `hint`: `&'static str`
- `name`: `&'static str`

**Returns** `Element`

### text

```rust
fn text(size: f32) -> TextStyle
```

The style of all other text, times a size.

**Parameters**

- `size`: `f32`

**Returns** `TextStyle`

### theme

```rust
fn theme() -> Theme
```

The theme of the window. Outlines have the colour of the canvas, and fields are flat and
dark.

**Returns** `Theme`

### title

```rust
fn title(text: impl Into<String>, buttons: impl IntoIterator<Item = Element>) -> Element
```

A heading that stays the same.

**Parameters**

- `text`: `impl Into<String>`
- `buttons`: `impl IntoIterator<Item = Element>`

**Returns** `Element`

### width

```rust
fn width(line: &str) -> f32
```

How wide a text is at size 1. Every text is measured once.

**Parameters**

- `line`: `&str`

**Returns** `f32`

## Constants

### ADD

```rust
const ADD: Icon = _;
```

A plus with a body.

### AXES

```rust
const AXES: [Color; 3] = _;
```

The three axes.

### BAR

```rust
const BAR: Color = _;
```

Bars and panels.

### BIN

```rust
const BIN: Icon = _;
```

A bin with a body.

### BRUSH

```rust
const BRUSH: Icon = _;
```

Painting in the scene.

### CAMERA

```rust
const CAMERA: Icon = _;
```

A camera.

### CANVAS

```rust
const CANVAS: Color = _;
```

Behind the 3D view, and tabs that are open.

### CARD

```rust
const CARD: Color = _;
```

Fields, headings of sections and what lies over the 3D view.

### CARE

```rust
const CARE: Color = _;
```

Something that may go wrong.

### CHAIN

```rust
const CHAIN: Icon = _;
```

A link of a chain.

### CHOSEN

```rust
const CHOSEN: Color = _;
```

Behind a row or tile that is selected. Faint, so that icons and names stand out.

### CLOSE

```rust
const CLOSE: Icon = _;
```

A cross in a circle.

### CODE

```rust
const CODE: Icon = _;
```

A file with code.

### COPY

```rust
const COPY: Icon = _;
```

Two sheets.

### CROSS

```rust
const CROSS: Icon = _;
```

A cross.

### DOWN

```rust
const DOWN: Icon = _;
```

An arrow down.

### DUPLICATE

```rust
const DUPLICATE: Icon = _;
```

One that is there twice.

### EDGE

```rust
const EDGE: Color = _;
```

The edge around what is selected in the scene.

### EFFECT

```rust
const EFFECT: Icon = _;
```

Sparkles.

### ERASER

```rust
const ERASER: Icon = _;
```

Taking paint away.

### EYE

```rust
const EYE: Icon = _;
```

Something is seen.

### FEET

```rust
const FEET: Icon = _;
```

Two footprints.

### FILE

```rust
const FILE: Icon = _;
```

A sheet.

### FIT

```rust
const FIT: Icon = _;
```

Shows everything.

### FOUND

```rust
const FOUND: Color = _;
```

Behind letters that a search has found.

### GO

```rust
const GO: Color = _;
```

Something runs.

### GRAPH

```rust
const GRAPH: Icon = _;
```

An arrow that flows.

### HALT

```rust
const HALT: Color = _;
```

It can be stopped.

### HIGH

```rust
const HIGH: f32 = 34.0;
```

How high a row is.

### HOLE

```rust
const HOLE: Icon = _;
```

A circle of dashes, for a hole.

### LABEL

```rust
const LABEL: Color = _;
```

Other text, and what is turned off.

### LEAF

```rust
const LEAF: Icon = _;
```

A leaf.

### LEVEL

```rust
const LEVEL: Icon = _;
```

A gauge.

### LEVEL_GROUND

```rust
const LEVEL_GROUND: Icon = _;
```

Two level lines, for even ground.

### LIST

```rust
const LIST: Icon = _;
```

Lines of a list.

### LONG

```rust
const LONG: f32 = 90.;
```

How long handles are, in pixels.

### MARK

```rust
const MARK: Icon = _;
```

A flag.

### MODEL

```rust
const MODEL: Icon = _;
```

A cube.

### MORE

```rust
const MORE: Icon = _;
```

Three dots.

### MOUNTAINS

```rust
const MOUNTAINS: Icon = _;
```

Mountains, for land.

### MOVE

```rust
const MOVE: Icon = _;
```

Four arrows from the middle.

### NEW

```rust
const NEW: Icon = _;
```

A new sheet.

### NOISE

```rust
const NOISE: Icon = _;
```

A line without order.

### OPEN

```rust
const OPEN: Icon = _;
```

An open folder.

### PALETTE

```rust
const PALETTE: Icon = _;
```

Colours and materials.

### PART

```rust
const PART: Icon = _;
```

A piece of a puzzle.

### PAUSE

```rust
const PAUSE: Icon = _;
```

Two bars.

### PERSON

```rust
const PERSON: Icon = _;
```

Somebody who walks.

### PLANT

```rust
const PLANT: Icon = _;
```

A small plant.

### PLAY

```rust
const PLAY: Icon = _;
```

Begins.

### PLUS

```rust
const PLUS: Icon = _;
```

A plus.

### RAIN

```rust
const RAIN: Icon = _;
```

A cloud with rain.

### RAMP

```rust
const RAMP: Icon = _;
```

A triangle, for a way that goes up.

### REDO

```rust
const REDO: Icon = _;
```

Forwards in time.

### RENAME

```rust
const RENAME: Icon = _;
```

A pencil.

### RESET

```rust
const RESET: Icon = _;
```

As in the beginning.

### RIGHT

```rust
const RIGHT: Icon = _;
```

An arrow to the right.

### ROAD

```rust
const ROAD: Icon = _;
```

A road that goes to the horizon.

### SAVE

```rust
const SAVE: Icon = _;
```

A disk.

### SCENE

```rust
const SCENE: Icon = _;
```

A film.

### SEARCH

```rust
const SEARCH: Icon = _;
```

A magnifier.

### SELECTED

```rust
const SELECTED: Color = _;
```

What is selected or on.

### SETTINGS

```rust
const SETTINGS: Icon = _;
```

Sliders.

### SHOVEL

```rust
const SHOVEL: Icon = _;
```

A shovel.

### SLIDE

```rust
const SLIDE: Icon = _;
```

An arrow that goes down.

### SLIDERS

```rust
const SLIDERS: Icon = _;
```

Sliders.

### SOUND

```rust
const SOUND: Icon = _;
```

A sound.

### STAIRS

```rust
const STAIRS: Icon = _;
```

Stairs.

### STAMP

```rust
const STAMP: Icon = _;
```

A stamp.

### STEP

```rust
const STEP: Icon = _;
```

One step.

### STOP

```rust
const STOP: Icon = _;
```

A square.

### SWAP

```rust
const SWAP: Icon = _;
```

Two arrows that go around, for one in place of another.

### TITLE

```rust
const TITLE: Color = _;
```

Text that matters.

### TRASH

```rust
const TRASH: Icon = _;
```

A bin.

### TREE

```rust
const TREE: Icon = _;
```

A tree with a round crown.

### TURN

```rust
const TURN: Icon = _;
```

Around.

### UNDO

```rust
const UNDO: Icon = _;
```

Back in time.

### UP

```rust
const UP: Icon = _;
```

An arrow up.

### WAIT

```rust
const WAIT: Color = _;
```

It waits.

### WARNING

```rust
const WARNING: Icon = _;
```

A triangle with a mark.

### WATER

```rust
const WATER: Icon = _;
```

Rivers and lakes.

### WAVES

```rust
const WAVES: Icon = _;
```

Waves, for something that gets even.

### WIRE

```rust
const WIRE: Color = _;
```

Lines, and text that matters least.

### WRONG

```rust
const WRONG: Color = _;
```

Something that went wrong.

## Type aliases

### Mark

```rust
type Mark = (String, u32);
```

An item: the line, and its number.
