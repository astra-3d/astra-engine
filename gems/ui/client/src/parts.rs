//! The parts of a scene that make up the interface of a game.

use std::path::Path;
use std::sync::Arc;

use astra_engine_client::prelude::*;
use astra_engine_client::render::Hidden;
use astra_engine_client::scene::{
    AddPart, Holds, Offer, Part, PartKind, Property, Settings, Value,
};
use astra_render::GpuLayer;

use crate::layout::Shaped;

/// The key of the part that says where something of the interface is.
pub const PLACE: &str = "place";
/// The key of the part that is an area behind others, and puts them in a row or a column.
pub const PANEL: &str = "panel";
/// The key of the part that shows a text.
pub const TEXT: &str = "text";
/// The key of the part that can be clicked.
pub const BUTTON: &str = "button";
/// The key of the part that shows how much there is of something.
pub const BAR: &str = "bar";
/// The key of the part with which the player sets a number.
pub const SLIDER: &str = "slider";
/// The key of the part that the player turns on and off.
pub const SWITCH: &str = "switch";
/// The key of the part into which the player writes.
pub const FIELD: &str = "field";
/// The key of the part that shows a picture.
pub const PICTURE: &str = "picture";

/// Where something of the interface is, and how large. Lengths are in points: a screen is 1080
/// points high, however many pixels it has.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// To which side it is put: 0 is left or top, 0.5 the middle, and 1 right or bottom.
    pub at: [f32; 2],
    /// How far it is moved from there, inwards.
    pub offset: [f32; 2],
    /// Its width and height. 0 is as large as what is in it.
    pub size: [f32; 2],
    /// Whether it takes all the room that there is, across and down.
    pub fills: [bool; 2],
    /// Not at a side of the screen but over its place in the world, up to this distance.
    pub over: Option<f32>,
    /// What has a higher number is in front.
    pub layer: i32,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            at: [0.0; 2],
            offset: [0.0; 2],
            size: [0.0; 2],
            fills: [false; 2],
            over: None,
            layer: 0,
        }
    }
}

/// On what has got its place from a scene. A panel has one of its own before that.
#[derive(Component)]
struct Begun;

/// How the things in a [`Panel`] are arranged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Inside {
    /// Each is where its [`Place`] says.
    #[default]
    Freely,
    /// One below the other.
    Column,
    /// Side by side.
    Row,
}

/// An area behind what is inside of it. Colours of the interface are red, green, blue and opacity
/// as people write them.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Place, Scrolled)]
pub struct Panel {
    /// Its colour.
    pub color: [f32; 4],
    /// The radius of its corners.
    pub round: f32,
    /// The width of the line around it.
    pub border: f32,
    /// The colour of that line.
    pub border_color: [f32; 4],
    /// How the things in it are arranged.
    pub inside: Inside,
    /// The room between them.
    pub gap: f32,
    /// The room between them and its sides.
    pub padding: f32,
    /// Whether clicks stop at it, and do not reach the game behind.
    pub stops_clicks: bool,
    /// Whether what does not fit is reached with the wheel, instead of being outside of it.
    pub scrolls: bool,
}

/// How far a [`Panel`] that scrolls is scrolled, in points.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Scrolled {
    /// How far it is now.
    pub by: f32,
    /// Where it is going.
    pub goal: f32,
    /// A place between 0, the beginning, and 1, the end, for the next picture.
    pub part: Option<f32>,
}

/// A text.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Place, Shaped)]
pub struct Text {
    /// What it says.
    pub text: String,
    /// How large the letters are.
    pub size: f32,
    /// Their colour.
    pub color: [f32; 4],
    /// Whether they are bold.
    pub is_bold: bool,
    /// Where lines are if it is wider than they are: 0 is left, 0.5 the middle and 1 right.
    pub align: f32,
    /// Whether it has a shadow, so that it can be read over anything.
    pub has_shadow: bool,
    /// A font of the project.
    pub font: Option<Arc<Path>>,
}

/// Something to click on. Scripts on it, or on anything that it is inside of, are told with
/// [`on_click`](astra_engine_client::script::Script::on_click).
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Place, Shaped)]
pub struct Button {
    /// What it says.
    pub text: String,
    /// How large the letters are.
    pub size: f32,
    /// The colour of the letters.
    pub ink: [f32; 4],
    /// The colour of the button.
    pub color: [f32; 4],
    /// The radius of its corners.
    pub round: f32,
    /// Whether it cannot be clicked for now.
    pub is_off: bool,
}

/// How much there is of something, such as health.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Place)]
pub struct Bar {
    /// How much there is.
    pub value: f32,
    /// How much there can be.
    pub most: f32,
    /// The colour of what there is.
    pub color: [f32; 4],
    /// The colour of what is missing.
    pub back: [f32; 4],
    /// The radius of its corners.
    pub round: f32,
}

/// A number that the player sets. Scripts are told with
/// [`on_change`](astra_engine_client::script::Script::on_change).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Place)]
pub struct Slider {
    /// What it is set to.
    pub value: f32,
    /// The least and the greatest.
    pub range: [f32; 2],
    /// It goes in steps of this size. 0 is without steps.
    pub step: f32,
    /// The colour of its filled side.
    pub color: [f32; 4],
}

/// Something that the player turns on and off. Scripts are told with
/// [`on_change`](astra_engine_client::script::Script::on_change), with 1 or 0.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Place, Shaped)]
pub struct Switch {
    /// Whether it is on.
    pub is_on: bool,
    /// What it says beside it.
    pub text: String,
    /// How large the letters are.
    pub size: f32,
    /// The colour of the letters.
    pub ink: [f32; 4],
    /// Its colour while it is on.
    pub color: [f32; 4],
}

/// A line of text that the player writes, such as a name. Scripts are told with
/// [`on_write`](astra_engine_client::script::Script::on_write) and
/// [`on_enter`](astra_engine_client::script::Script::on_enter).
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Place, Shaped)]
pub struct Field {
    /// What is written in it.
    pub text: String,
    /// Shown while nothing is written.
    pub hint: String,
    /// How large the letters are.
    pub size: f32,
    /// The colour of the letters.
    pub ink: [f32; 4],
    /// The colour behind them.
    pub color: [f32; 4],
    /// The radius of its corners.
    pub round: f32,
    /// How many letters there is room for. 0 is without an end.
    pub most: u32,
    /// Whether nothing can be written for now.
    pub is_off: bool,
}

/// A picture from a file.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Place)]
pub struct Picture {
    /// The pixels, and how many there are across and down.
    pub image: Option<(GpuLayer, [u32; 2])>,
    /// The radius of its corners.
    pub round: f32,
}

const SIDES: &[&str] = &[
    "Top left",
    "Top",
    "Top right",
    "Left",
    "Middle",
    "Right",
    "Bottom left",
    "Bottom",
    "Bottom right",
];
const ON_SCREEN: &str = "On the screen";
const OVER: &str = "Over its object";

const WHITE: [f32; 3] = [1.0; 3];
const BLUE: [f32; 3] = [0.16, 0.44, 0.92];
const DARK: [f32; 3] = [0.055, 0.07, 0.09];

const fn points(
    key: &'static str,
    label: &'static str,
    about: &'static str,
    default: f32,
) -> Property {
    Property::number(key, label, about, default, (0.0, 4000.0), "")
}

const PLACE_PROPERTIES: &[Property] = &[
    Property::new(
        "on",
        "Where",
        "On the screen, or over the place of its object in the world, like a name.",
        Holds::Choice(&[ON_SCREEN, OVER]),
    ),
    Property::new(
        "at",
        "Side",
        "The side of the screen, or of the panel that it is in, to which it is put.",
        Holds::Choice(SIDES),
    )
    .only("on", &[ON_SCREEN]),
    Property::number(
        "x",
        "Across",
        "How far it is moved inwards from that side. A screen is 1080 high.",
        0.0,
        (-4000.0, 4000.0),
        "",
    ),
    Property::number(
        "y",
        "Down",
        "How far it is moved inwards from the top or the bottom.",
        0.0,
        (-4000.0, 4000.0),
        "",
    ),
    points("width", "Width", "0 is as wide as what is in it.", 0.0),
    points("height", "Height", "0 is as high as what is in it.", 0.0),
    Property::new(
        "fills",
        "Fills",
        "It takes all the room of the screen, or of its panel.",
        Holds::Choice(&["Nothing", "The width", "The height", "Everything"]),
    ),
    Property::number(
        "reach",
        "Seen up to",
        "From further away it is not shown.",
        30.0,
        (0.0, 10_000.0),
        "m",
    )
    .only("on", &[OVER]),
    Property::new(
        "layer",
        "Layer",
        "What has a higher number is in front.",
        Holds::Whole {
            default: 0,
            range: (-1000, 1000),
        },
    ),
    Property::new(
        "hidden",
        "Hidden at first",
        "The game begins without it, until a script shows it. In the editor it is only seen while \
         it or something inside of it is selected.",
        Holds::Switch(false),
    ),
];

const PANEL_PROPERTIES: &[Property] = &[
    Property::new("color", "Color", "Its colour.", Holds::Color(DARK)),
    Property::number(
        "opacity",
        "Opacity",
        "0 is not seen at all, and 1 hides what is behind it.",
        0.82,
        (0.0, 1.0),
        "",
    ),
    points("round", "Round", "The radius of its corners.", 18.0),
    points("border", "Line", "The width of a line around it.", 0.0),
    Property::new(
        "border_color",
        "Color of the line",
        "The colour of the line around it.",
        Holds::Color([0.35, 0.4, 0.47]),
    ),
    Property::new(
        "inside",
        "Inside",
        "How the things in it are arranged.",
        Holds::Choice(&["In a column", "In a row", "Freely"]),
    ),
    points("gap", "Gap", "The room between them.", 14.0)
        .only("inside", &["In a column", "In a row"]),
    points(
        "padding",
        "Padding",
        "The room between them and its sides.",
        24.0,
    ),
    Property::new(
        "stops",
        "Stops clicks",
        "Clicks on it do not reach the game behind it.",
        Holds::Switch(true),
    ),
    Property::new(
        "scrolls",
        "Scrolls",
        "What does not fit is reached with the wheel. Give it a height, or it is as high as the \
         screen allows.",
        Holds::Switch(false),
    )
    .only("inside", &["In a column", "In a row"]),
];

const TEXT_PROPERTIES: &[Property] = &[
    Property::new(
        "text",
        "Text",
        "What it says. \\n begins a new line.",
        Holds::Text("Text"),
    ),
    points("size", "Size", "How large the letters are.", 32.0),
    Property::new(
        "color",
        "Color",
        "The colour of the letters.",
        Holds::Color(WHITE),
    ),
    Property::number(
        "opacity",
        "Opacity",
        "0 is not seen at all.",
        1.0,
        (0.0, 1.0),
        "",
    ),
    Property::new("bold", "Bold", "Thicker letters.", Holds::Switch(true)),
    Property::new(
        "align",
        "Lines",
        "Where the lines are if there is more room.",
        Holds::Choice(&["Left", "In the middle", "Right"]),
    ),
    Property::new(
        "shadow",
        "Shadow",
        "Makes it readable over anything.",
        Holds::Switch(true),
    ),
    Property::new(
        "font",
        "Font",
        "A font of the project. Without one it is Inter.",
        Holds::File(&["ttf", "otf"]),
    ),
];

const BUTTON_PROPERTIES: &[Property] = &[
    Property::new("text", "Text", "What it says.", Holds::Text("Button")),
    points("size", "Size", "How large the letters are.", 28.0),
    Property::new(
        "ink",
        "Color of the text",
        "The colour of the letters.",
        Holds::Color(WHITE),
    ),
    Property::new(
        "color",
        "Color",
        "The colour of the button.",
        Holds::Color(BLUE),
    ),
    points("round", "Round", "The radius of its corners.", 12.0),
    Property::new(
        "off",
        "Off",
        "It cannot be clicked for now.",
        Holds::Switch(false),
    ),
];

const BAR_PROPERTIES: &[Property] = &[
    Property::number("value", "Value", "How much there is.", 70.0, (0.0, 1e6), ""),
    Property::number(
        "most",
        "Most",
        "How much there can be.",
        100.0,
        (0.001, 1e6),
        "",
    ),
    Property::new(
        "color",
        "Color",
        "The colour of what there is.",
        Holds::Color([0.3, 0.82, 0.42]),
    ),
    Property::new(
        "back",
        "Color behind",
        "The colour of what is missing.",
        Holds::Color(DARK),
    ),
    points("round", "Round", "The radius of its corners.", 100.0),
];

const SLIDER_PROPERTIES: &[Property] = &[
    Property::number("value", "Value", "What it is set to.", 0.5, (-1e6, 1e6), ""),
    Property::number("least", "Least", "At its left end.", 0.0, (-1e6, 1e6), ""),
    Property::number("most", "Most", "At its right end.", 1.0, (-1e6, 1e6), ""),
    Property::number("step", "Step", "0 is without steps.", 0.0, (0.0, 1e6), ""),
    Property::new(
        "color",
        "Color",
        "The colour of its filled side.",
        Holds::Color(BLUE),
    ),
];

const SWITCH_PROPERTIES: &[Property] = &[
    Property::new("on", "On", "Whether it is on.", Holds::Switch(false)),
    Property::new(
        "text",
        "Text",
        "What it says beside it.",
        Holds::Text("Switch"),
    ),
    points("size", "Size", "How large the letters are.", 28.0),
    Property::new(
        "ink",
        "Color of the text",
        "The colour of the letters.",
        Holds::Color(WHITE),
    ),
    Property::new(
        "color",
        "Color",
        "Its colour while it is on.",
        Holds::Color(BLUE),
    ),
];

const FIELD_PROPERTIES: &[Property] = &[
    Property::new("text", "Text", "What is written in it.", Holds::Text("")),
    Property::new(
        "hint",
        "Hint",
        "Shown while nothing is written.",
        Holds::Text("Write here"),
    ),
    points("size", "Size", "How large the letters are.", 28.0),
    Property::new(
        "ink",
        "Color of the text",
        "The colour of the letters.",
        Holds::Color(WHITE),
    ),
    Property::new(
        "color",
        "Color",
        "The colour behind them.",
        Holds::Color([0.13, 0.16, 0.2]),
    ),
    points("round", "Round", "The radius of its corners.", 12.0),
    Property::new(
        "most",
        "Letters",
        "How many there is room for. 0 is without an end.",
        Holds::Whole {
            default: 0,
            range: (0, 10_000),
        },
    ),
    Property::new(
        "off",
        "Off",
        "Nothing can be written for now.",
        Holds::Switch(false),
    ),
];

const PICTURE_PROPERTIES: &[Property] = &[
    Property::new(
        "file",
        "File",
        "The picture.",
        Holds::File(&["png", "jpg", "jpeg"]),
    ),
    points("round", "Round", "The radius of its corners.", 0.0),
];

fn rgba([r, g, b]: [f32; 3], opacity: f32) -> [f32; 4] {
    [r, g, b, opacity]
}

/// Files and the inspector have one line.
fn lines(text: &str) -> String {
    text.replace("\\n", "\n")
}

fn place(set: &Settings<'_>) -> Place {
    let side = SIDES.iter().position(|s| *s == set.choice("at"));
    let side = side.unwrap_or(0);
    let is_over = set.choice("on") == OVER;
    let fills = set.choice("fills");
    Place {
        at: if is_over {
            [0.5; 2]
        } else {
            [side % 3, side / 3].map(|i| i as f32 / 2.0)
        },
        offset: [set.number("x"), set.number("y")],
        size: [set.number("width"), set.number("height")],
        fills: ["The width", "The height"].map(|own| fills == own || fills == "Everything"),
        over: is_over.then(|| set.number("reach")),
        layer: set.whole("layer"),
    }
}

fn panel(set: &Settings<'_>) -> Panel {
    Panel {
        color: rgba(set.color("color"), set.number("opacity")),
        round: set.number("round"),
        border: set.number("border"),
        border_color: rgba(set.color("border_color"), 1.0),
        inside: match set.choice("inside") {
            "In a column" => Inside::Column,
            "In a row" => Inside::Row,
            _ => Inside::Freely,
        },
        gap: set.number("gap"),
        padding: set.number("padding"),
        stops_clicks: set.switch("stops"),
        scrolls: set.switch("scrolls") && set.choice("inside") != "Freely",
    }
}

fn text(set: &Settings<'_>, folder: &Path) -> Text {
    let font = set.text("font");
    Text {
        text: lines(set.text("text")),
        size: set.number("size"),
        color: rgba(set.color("color"), set.number("opacity")),
        is_bold: set.switch("bold"),
        align: match set.choice("align") {
            "Left" => 0.0,
            "Right" => 1.0,
            _ => 0.5,
        },
        has_shadow: set.switch("shadow"),
        font: (!font.is_empty()).then(|| folder.join(font).into()),
    }
}

fn button(set: &Settings<'_>) -> Button {
    Button {
        text: lines(set.text("text")),
        size: set.number("size"),
        ink: rgba(set.color("ink"), 1.0),
        color: rgba(set.color("color"), 1.0),
        round: set.number("round"),
        is_off: set.switch("off"),
    }
}

fn picture(world: &mut World, set: &Settings<'_>, folder: &Path) -> Picture {
    let file = set.text("file");
    let image = (!file.is_empty())
        .then(|| world.resource_mut::<Images>().read(&folder.join(file)))
        .flatten();
    Picture {
        image,
        round: set.number("round"),
    }
}

type Pixels = (GpuLayer, [u32; 2]);

/// Pictures that were read, so that many things can show the same one.
#[derive(Resource, Default)]
pub(crate) struct Images(std::collections::HashMap<Box<Path>, Option<Pixels>>);

impl Images {
    fn read(&mut self, path: &Path) -> Option<Pixels> {
        if let Some(known) = self.0.get(path) {
            return known.clone();
        }
        let read = match image::open(path) {
            Ok(image) => {
                let image = image.into_rgba8();
                let size = [image.width(), image.height()];
                let color = |p: &image::Rgba<u8>| {
                    let [r, g, b, a] = p.0;
                    astra_core::Color::from_rgba8(r, g, b, a)
                };
                let pixels: Vec<_> = image.pixels().map(color).collect();
                Some((GpuLayer::from_pixels(size[0], size[1], &pixels), size))
            }
            Err(error) => {
                log::error!(file = %path.display(), "cannot show this picture: {error}");
                None
            }
        };
        self.0.insert(path.into(), read.clone());
        read
    }
}

pub(crate) fn add(app: &mut App) {
    app.init_resource::<Images>();
    let kinds = [
        PartKind::with(
            PLACE,
            "Place on the screen",
            "Where a part of the interface is.",
            PLACE_PROPERTIES,
            |world, entity, set, _| {
                let mut entity = world.entity_mut(entity);
                // Later changes do not close a menu that is open.
                if set.switch("hidden") && !entity.contains::<Begun>() {
                    entity.insert(Hidden);
                }
                entity.insert((place(set), Begun));
            },
            |world, entity| {
                world.entity_mut(entity).remove::<(Place, Begun)>();
            },
        )
        .along_with(&[PANEL, TEXT, BUTTON, BAR, SLIDER, SWITCH, FIELD, PICTURE]),
        PartKind::new(
            PANEL,
            "Panel",
            "An area behind other things, which puts them in order.",
            PANEL_PROPERTIES,
            panel,
        ),
        PartKind::with(
            TEXT,
            "Text",
            "Words and numbers, on the screen or over things.",
            TEXT_PROPERTIES,
            |world, entity, set, folder| {
                world.entity_mut(entity).insert(text(set, folder));
            },
            |world, entity| {
                world.entity_mut(entity).remove::<Text>();
            },
        ),
        PartKind::new(
            BUTTON,
            "Button",
            "Something to click on. Scripts hear about it in on_click.",
            BUTTON_PROPERTIES,
            button,
        ),
        PartKind::new(
            BAR,
            "Bar",
            "How much there is of something, such as health.",
            BAR_PROPERTIES,
            |set| Bar {
                value: set.number("value"),
                most: set.number("most"),
                color: rgba(set.color("color"), 1.0),
                back: rgba(set.color("back"), 0.75),
                round: set.number("round"),
            },
        ),
        PartKind::new(
            SLIDER,
            "Slider",
            "A number that the player sets. Scripts hear about it in on_change.",
            SLIDER_PROPERTIES,
            |set| Slider {
                value: set.number("value"),
                range: [set.number("least"), set.number("most")],
                step: set.number("step"),
                color: rgba(set.color("color"), 1.0),
            },
        ),
        PartKind::new(
            SWITCH,
            "Switch",
            "Something to turn on and off. Scripts hear about it in on_change.",
            SWITCH_PROPERTIES,
            |set| Switch {
                is_on: set.switch("on"),
                text: lines(set.text("text")),
                size: set.number("size"),
                ink: rgba(set.color("ink"), 1.0),
                color: rgba(set.color("color"), 1.0),
            },
        ),
        PartKind::new(
            FIELD,
            "Text field",
            "A line that the player writes. Scripts hear about it in on_write and on_enter.",
            FIELD_PROPERTIES,
            |set| Field {
                text: set.text("text").into(),
                hint: set.text("hint").into(),
                size: set.number("size"),
                ink: rgba(set.color("ink"), 1.0),
                color: rgba(set.color("color"), 1.0),
                round: set.number("round"),
                most: u32::try_from(set.whole("most")).unwrap_or(0),
                is_off: set.switch("off"),
            },
        ),
        PartKind::with(
            PICTURE,
            "Picture",
            "A picture from a file, such as an icon.",
            PICTURE_PROPERTIES,
            |world, entity, set, folder| {
                let picture = picture(world, set, folder);
                world.entity_mut(entity).insert(picture);
            },
            |world, entity| {
                world.entity_mut(entity).remove::<Picture>();
            },
        ),
    ];
    for kind in kinds {
        app.add_part(kind);
    }
    let words = |text: &str| Value::Text(text.into());
    let over = Part::new(PLACE)
        .with("on", words(OVER))
        .with("y", Value::Number(-20.0));
    // What it is comes first, as its icon stands for the object.
    let on = |part: Part| vec![part, Part::new(PLACE)];
    let middle = Part::new(PLACE).with("at", words("Middle"));
    let name = Part::new(TEXT).with("size", Value::Number(24.0));
    let list = Part::new(PANEL).with("scrolls", Value::Switch(true));
    let list_place = middle.clone().with("height", Value::Number(400.0));
    let list_place = list_place.with("width", Value::Number(480.0));
    let offers = [
        ("Text", on(Part::new(TEXT))),
        ("Button", on(Part::new(BUTTON))),
        ("Panel", vec![Part::new(PANEL), middle]),
        ("List that scrolls", vec![list, list_place]),
        ("Bar", on(Part::new(BAR))),
        ("Slider", on(Part::new(SLIDER))),
        ("Switch", on(Part::new(SWITCH))),
        ("Text field", on(Part::new(FIELD))),
        ("Picture", on(Part::new(PICTURE))),
        ("Name over a thing", vec![name, over]),
    ];
    for (name, parts) in offers {
        app.add_offer(Offer {
            menu: "Interface",
            name,
            parts,
        });
    }
}
