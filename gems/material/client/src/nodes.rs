//! The kinds of nodes. Each is only data: its inputs, and the WGSL that it becomes.

use Holds::{Fit, Texture, Wide};

/// What goes through a port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// So many numbers, from 1 to 4. One number also fits where more are asked for.
    Wide(u8),
    /// As many numbers as the widest input of the node that also fits.
    Fit,
    /// A texture.
    Texture,
}

/// What an input has without a link.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unlinked {
    /// This number in every part, or the one in the file.
    Number(f32),
    /// These numbers, or those in the file.
    Numbers(&'static [f32]),
    /// This WGSL, such as the texture coordinates of the mesh.
    Code(&'static str),
    /// It has to have a link.
    Nothing,
}

/// Something that goes into a node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    /// What the file calls it.
    pub key: &'static str,
    /// What people see.
    pub name: &'static str,
    /// What fits.
    pub holds: Holds,
    /// What it is without a link.
    pub unlinked: Unlinked,
}

/// Something that comes out of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Output {
    /// What the file calls it.
    pub key: &'static str,
    /// What people see.
    pub name: &'static str,
    /// What it is.
    pub holds: Holds,
    /// WGSL. `{key}` is an input, `{it}` the [`body`](NodeKind::body).
    pub code: &'static str,
}

/// A kind of node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeKind {
    /// What the file calls it.
    pub key: &'static str,
    /// What people see.
    pub name: &'static str,
    /// The group in the menu.
    pub group: &'static str,
    /// What it does, in a sentence.
    pub about: &'static str,
    /// What goes in.
    pub inputs: &'static [Input],
    /// What comes out.
    pub outputs: &'static [Output],
    /// WGSL that is worked out once for all outputs, or nothing.
    pub body: &'static str,
    /// The body for coordinates that jump from pixel to pixel, or nothing if it is the same.
    /// `{smooth}` are those of the input `uv` without jumps.
    pub jumps: &'static str,
    /// What an output with two numbers is without jumps, if the node makes some.
    pub smooth: &'static str,
    /// How it works where corners are moved.
    pub corner: Corner,
    /// The names of the functions in `library.wgsl` that it calls.
    pub needs: &'static [&'static str],
    /// What makes it more than WGSL.
    pub role: Role,
}

/// How a node works where corners are moved. There are no pixels then, so nothing is known about
/// the ones beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    /// The same.
    Same,
    /// Another function takes the place of this one.
    Calls(&'static str, &'static str),
    /// Not at all.
    Never,
}

/// What a node is to the compiler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// It is only its WGSL.
    Plain,
    /// Numbers in the graph itself, in the value `value`.
    Fixed,
    /// What each material has for itself, called by the value `name`. A texture can have
    /// `numbers` instead of `color` in its value `holds`.
    Parameter,
    /// Where everything ends: how the surface looks.
    Surface,
}

const NODE: NodeKind = NodeKind {
    key: "",
    name: "",
    group: "",
    about: "",
    inputs: &[],
    outputs: &[],
    body: "",
    jumps: "",
    smooth: "",
    corner: Corner::Same,
    needs: &[],
    role: Role::Plain,
};

const fn input(key: &'static str, name: &'static str, holds: Holds, number: f32) -> Input {
    let unlinked = Unlinked::Number(number);
    Input {
        key,
        name,
        holds,
        unlinked,
    }
}

const fn from(key: &'static str, name: &'static str, holds: Holds, code: &'static str) -> Input {
    let unlinked = Unlinked::Code(code);
    Input {
        key,
        name,
        holds,
        unlinked,
    }
}

const fn output(key: &'static str, name: &'static str, holds: Holds, code: &'static str) -> Output {
    Output {
        key,
        name,
        holds,
        code,
    }
}

const UV: Input = from("uv", "Coordinates", Wide(2), "at.uv");
const TEXTURE: Input = Input {
    key: "texture",
    name: "Texture",
    holds: Texture,
    unlinked: Unlinked::Nothing,
};
const NORMAL: Input = from("normal", "Normal", Wide(3), "at.normal");
/// The parts of a colour of a texture.
const SAMPLED: &[Output] = &[
    output("color", "Colour", Wide(3), "{it}.rgb"),
    output("red", "Red", Wide(1), "{it}.r"),
    output("green", "Green", Wide(1), "{it}.g"),
    output("blue", "Blue", Wide(1), "{it}.b"),
    output("alpha", "Opacity", Wide(1), "{it}.a"),
];
const A: Input = input("a", "A", Fit, 0.0);
const B: Input = input("b", "B", Fit, 0.0);

/// A node of the group "Numbers" with one output that is as wide as its inputs.
const fn math(
    key: &'static str,
    name: &'static str,
    about: &'static str,
    inputs: &'static [Input],
    outputs: &'static [Output],
) -> NodeKind {
    NodeKind {
        key,
        name,
        group: "Numbers",
        about,
        inputs,
        outputs,
        ..NODE
    }
}

/// Something that the engine knows about the pixel.
const fn known(
    key: &'static str,
    name: &'static str,
    about: &'static str,
    outputs: &'static [Output],
) -> NodeKind {
    NodeKind {
        key,
        name,
        group: "Known",
        about,
        outputs,
        ..NODE
    }
}

macro_rules! fits {
    ($code:literal) => {
        &[output("out", "Result", Fit, $code)]
    };
}

/// The input of the surface for the way that its corners are moved.
pub(crate) const MOVED: &str = "moved";

/// All kinds, in the order of the menu.
pub const NODES: &[NodeKind] = &[
    NodeKind {
        key: "surface",
        name: "Surface",
        group: "Result",
        about: "How the surface looks. A graph has one of these",
        inputs: &[
            Input {
                key: "color",
                name: "Colour",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[0.8, 0.8, 0.8]),
            },
            input("roughness", "Roughness", Wide(1), 0.7),
            input("metallic", "Metal", Wide(1), 0.0),
            NORMAL,
            input("light", "Own light", Wide(3), 0.0),
            input("opacity", "Opacity", Wide(1), 1.0),
            // These are only for see-through ones.
            input("through", "Lets through", Wide(3), 0.0),
            input("bend", "Bends light", Wide(1), 0.0),
            input("thick", "Metres thick", Wide(1), 0.1),
            input("blur", "Blurs", Wide(1), 0.0),
            // Without a link there is no function for it.
            from(MOVED, "Moved by", Wide(3), "vec3f()"),
        ],
        role: Role::Surface,
        ..NODE
    },
    NodeKind {
        key: "number",
        name: "Number",
        group: "Values",
        about: "A number that is the same in every material of this kind",
        outputs: &[output("out", "Number", Wide(1), "")],
        role: Role::Fixed,
        ..NODE
    },
    NodeKind {
        key: "color",
        name: "Colour",
        group: "Values",
        about: "A colour that is the same in every material of this kind",
        outputs: &[output("out", "Colour", Wide(3), "")],
        role: Role::Fixed,
        ..NODE
    },
    NodeKind {
        key: "direction",
        name: "Three numbers",
        group: "Values",
        about: "A direction or a place that is the same in every material of this kind",
        outputs: &[output("out", "Numbers", Wide(3), "")],
        role: Role::Fixed,
        ..NODE
    },
    NodeKind {
        key: "own-number",
        name: "Own number",
        group: "Values",
        about: "A number with a name that each material can set",
        outputs: &[output("out", "Number", Wide(1), "")],
        role: Role::Parameter,
        ..NODE
    },
    NodeKind {
        key: "own-color",
        name: "Own colour",
        group: "Values",
        about: "A colour with a name that each material can set",
        outputs: &[output("out", "Colour", Wide(3), "")],
        role: Role::Parameter,
        ..NODE
    },
    NodeKind {
        key: "own-texture",
        name: "Own texture",
        group: "Textures",
        about: "A texture with a name that each material can set. It holds colours, or numbers such as roughness",
        outputs: &[output("out", "Texture", Texture, "")],
        role: Role::Parameter,
        ..NODE
    },
    NodeKind {
        key: "sample",
        name: "Look up a texture",
        group: "Textures",
        about: "The colour of a texture at some coordinates",
        inputs: &[TEXTURE, UV],
        outputs: SAMPLED,
        body: "look_up({texture}, {uv})",
        jumps: "look_up_at({texture}, {uv}, dpdx({smooth}), dpdy({smooth}))",
        corner: Corner::Calls("look_up(", "look_up_still("),
        ..NODE
    },
    NodeKind {
        key: "sample-varied",
        name: "Texture without repeats",
        group: "Textures",
        about: "A texture for large surfaces. Each spot shows another part of it, so that nobody sees it repeat",
        inputs: &[TEXTURE, UV, input("size", "Size of a spot", Wide(1), 2.0)],
        outputs: SAMPLED,
        body: "varied({texture}, {uv}, {smooth}, {size})",
        corner: Corner::Never,
        needs: &["noise", "varied"],
        ..NODE
    },
    NodeKind {
        key: "scatter",
        name: "Scatter a picture",
        group: "Textures",
        about: "A picture many times, such as leaves or stains: each somewhere else, turned and of another size. Its opacity tells where one lies",
        inputs: &[
            TEXTURE,
            UV,
            input("chance", "How many", Wide(1), 0.8),
            input("size", "Size", Wide(1), 0.7),
            input("vary", "Smaller ones", Wide(1), 0.5),
            input("turn", "Turned", Wide(1), 1.0),
        ],
        outputs: &[
            output("color", "Colour", Wide(3), "{it}.color.rgb"),
            output("alpha", "Opacity", Wide(1), "{it}.color.a"),
            output("own", "Number of the picture", Wide(1), "{it}.own"),
        ],
        body: "scattered({texture}, {uv}, {smooth}, {chance}, {size}, {vary}, {turn})",
        corner: Corner::Never,
        needs: &["noise", "scatter"],
        ..NODE
    },
    NodeKind {
        key: "three-sides",
        name: "Texture from three sides",
        group: "Textures",
        about: "A texture that is laid on from three sides, for things without good coordinates",
        inputs: &[
            TEXTURE,
            from("place", "Place", Wide(3), "at.world"),
            input("size", "Metres", Wide(1), 1.0),
            NORMAL,
            input("sharp", "Sharp", Wide(1), 4.0),
        ],
        outputs: SAMPLED,
        body: "three_sides({texture}, {place} * over1({size}), {normal}, {sharp})",
        corner: Corner::Never,
        needs: &["divide", "sides"],
        ..NODE
    },
    NodeKind {
        key: "bumps-texture",
        name: "Bumps from a texture",
        group: "Bumps",
        about: "Bends the surface as a normal map says. The texture has to hold numbers",
        inputs: &[
            TEXTURE,
            UV,
            input("strength", "Strength", Wide(1), 1.0),
            NORMAL,
        ],
        outputs: &[output(
            "out",
            "Normal",
            Wide(3),
            "bent_by(at, {normal}, {texture}, {uv}, {smooth}, {strength})",
        )],
        corner: Corner::Never,
        needs: &["bumps"],
        ..NODE
    },
    NodeKind {
        key: "bumps-color",
        name: "Bumps from a colour",
        group: "Bumps",
        about: "The same for a colour of a normal map that has already been looked up",
        inputs: &[
            Input {
                key: "color",
                name: "Colour",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[0.502, 0.502, 1.0]),
            },
            UV,
            input("strength", "Strength", Wide(1), 1.0),
            NORMAL,
        ],
        outputs: &[output(
            "out",
            "Normal",
            Wide(3),
            "bent(at, {normal}, {color}, {smooth}, {strength})",
        )],
        corner: Corner::Never,
        needs: &["bumps"],
        ..NODE
    },
    NodeKind {
        key: "bumps",
        name: "Bumps from a height",
        group: "Bumps",
        about: "Bends the surface as if it were so many metres higher, such as by noise",
        inputs: &[input("height", "Metres", Wide(1), 0.0), NORMAL],
        outputs: &[output(
            "out",
            "Normal",
            Wide(3),
            "raised(at, {normal}, {height})",
        )],
        corner: Corner::Never,
        needs: &["heights"],
        ..NODE
    },
    NodeKind {
        key: "parallax",
        name: "Depth",
        group: "Bumps",
        about: "Coordinates that look into the surface, so that it seems to have real depth. The red of the texture says how high it is",
        inputs: &[
            TEXTURE,
            UV,
            input("depth", "Metres", Wide(1), 0.05),
            input("steps", "Steps at most", Wide(1), 32.0),
        ],
        outputs: &[
            output("uv", "Coordinates", Wide(2), "{it}.xy"),
            output("deep", "How deep", Wide(1), "{it}.z"),
        ],
        body: "sunk(at, {texture}, {uv}, {smooth}, {depth}, {steps})",
        smooth: "{smooth}",
        corner: Corner::Never,
        needs: &["parallax"],
        ..NODE
    },
    known(
        "uv",
        "Coordinates",
        "Where the pixel is on the textures of the mesh",
        &[output("out", "Coordinates", Wide(2), "at.uv")],
    ),
    known(
        "place",
        "Place",
        "Where the pixel is in the world, in metres",
        &[output("out", "Place", Wide(3), "at.world")],
    ),
    known(
        "own-place",
        "Place on the thing",
        "Where the pixel is on the thing itself, in metres. A pattern from it goes along with what moves",
        &[output("out", "Place", Wide(3), "at.own")],
    ),
    NodeKind {
        needs: &["noise", "thing"],
        ..known(
            "thing",
            "Number of the thing",
            "Another number for each thing, from 0 to 1, so that they do not all look the same",
            &[output("out", "Number", Wide(1), "number_of(at.thing)")],
        )
    },
    known(
        "normal",
        "Normal",
        "Where the surface faces, in the world",
        &[output("out", "Normal", Wide(3), "at.normal")],
    ),
    known(
        "eye",
        "To the eye",
        "The direction from the pixel to the camera, and how far it is",
        &[
            output("out", "Direction", Wide(3), "at.eye"),
            output("far", "Metres", Wide(1), "at.far"),
        ],
    ),
    known(
        "time",
        "Time",
        "Seconds since the game began",
        &[output("out", "Seconds", Wide(1), "at.time")],
    ),
    NodeKind {
        corner: Corner::Never,
        needs: &["behind"],
        ..known(
            "gap",
            "Metres to what is behind",
            "How far it is from a see-through surface to the next solid thing behind it",
            &[output("out", "Metres", Wide(1), "gap(at)")],
        )
    },
    NodeKind {
        key: "soft-edge",
        name: "Soft edge",
        group: "Known",
        about: "0 where a see-through surface touches something, and 1 so many metres in front of it",
        inputs: &[input("size", "Metres", Wide(1), 0.3)],
        outputs: &[output(
            "out",
            "Number",
            Wide(1),
            "smoothstep(0.0, max({size}, 0.0001), gap(at))",
        )],
        corner: Corner::Never,
        needs: &["behind"],
        ..NODE
    },
    NodeKind {
        key: "behind",
        name: "Picture behind",
        group: "Textures",
        about: "The solid things behind a see-through surface, moved by a part of the picture and blurred, such as for hot air",
        inputs: &[
            input("by", "Moved by", Wide(2), 0.0),
            input("blur", "Blurred", Wide(1), 0.0),
        ],
        outputs: &[output(
            "out",
            "Colour",
            Wide(3),
            "picture_behind(at, {by}, {blur})",
        )],
        corner: Corner::Never,
        needs: &["behind"],
        ..NODE
    },
    math(
        "add",
        "Add",
        "A and B together",
        &[A, B],
        fits!("{a} + {b}"),
    ),
    math(
        "subtract",
        "Subtract",
        "A without B",
        &[A, B],
        fits!("{a} - {b}"),
    ),
    math(
        "multiply",
        "Multiply",
        "A times B",
        &[input("a", "A", Fit, 1.0), input("b", "B", Fit, 1.0)],
        fits!("{a} * {b}"),
    ),
    NodeKind {
        needs: &["divide"],
        ..math(
            "divide",
            "Divide",
            "A by B, and 0 where B is 0",
            &[A, input("b", "B", Fit, 1.0)],
            &[output("out", "Result", Fit, "{a} * over({b})")],
        )
    },
    math(
        "mix",
        "Mix",
        "From A to B, as far as Part says",
        &[
            A,
            input("b", "B", Fit, 1.0),
            input("part", "Part", Fit, 0.5),
        ],
        fits!("mix({a}, {b}, {part})"),
    ),
    math(
        "clamp",
        "Keep between",
        "Not below Least and not above Most",
        &[
            A,
            input("least", "Least", Fit, 0.0),
            input("most", "Most", Fit, 1.0),
        ],
        fits!("min(max({a}, {least}), {most})"),
    ),
    math(
        "step",
        "Soft step",
        "0 below From, 1 above To, and soft between them",
        &[
            input("from", "From", Fit, 0.0),
            input("to", "To", Fit, 1.0),
            A,
        ],
        fits!("smoothstep({from}, {to}, {a})"),
    ),
    math(
        "power",
        "Power",
        "A to the power of B. A below 0 counts as 0",
        &[input("a", "A", Fit, 1.0), input("b", "B", Fit, 2.0)],
        fits!("pow(max({a}, {b} * 0.0), {b})"),
    ),
    math(
        "sine",
        "Sine",
        "A wave from -1 to 1",
        &[A],
        fits!("sin({a})"),
    ),
    math(
        "fraction",
        "Fraction",
        "What is behind the point, so that it begins again at every whole number",
        &[A],
        fits!("fract({a})"),
    ),
    math(
        "absolute",
        "Without sign",
        "A, and never below 0",
        &[A],
        fits!("abs({a})"),
    ),
    math("one-minus", "One minus", "1 - A", &[A], fits!("1.0 - {a}")),
    NodeKind {
        group: "Directions",
        ..math(
            "dot",
            "Alike",
            "How much two directions are the same: 1 for the same, -1 for opposite ones",
            &[input("a", "A", Wide(3), 0.0), input("b", "B", Wide(3), 0.0)],
            &[output("out", "Number", Wide(1), "dot({a}, {b})")],
        )
    },
    NodeKind {
        group: "Directions",
        needs: &["direction"],
        ..math(
            "normalize",
            "Length one",
            "The same direction with a length of 1",
            &[input("a", "A", Wide(3), 0.0)],
            &[output("out", "Direction", Wide(3), "direction({a})")],
        )
    },
    NodeKind {
        group: "Directions",
        ..math(
            "to-thing",
            "World to thing",
            "A direction in the world, as the thing sees it",
            &[input("a", "A", Wide(3), 0.0)],
            &[output("out", "Direction", Wide(3), "to_own(at.thing, {a})")],
        )
    },
    NodeKind {
        group: "Directions",
        ..math(
            "from-thing",
            "Thing to world",
            "A direction on the thing, such as up along its own axis, in the world",
            &[input("a", "A", Wide(3), 0.0)],
            &[output(
                "out",
                "Direction",
                Wide(3),
                "from_own(at.thing, {a})",
            )],
        )
    },
    NodeKind {
        key: "wind",
        name: "Wind",
        group: "Movement",
        about: "How wind bends grass, leaves or cloth. Lead it to \"Moved by\" of the surface",
        inputs: &[
            from("high", "Metres above the root", Wide(1), "at.own.y"),
            Input {
                key: "blows",
                name: "Direction",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[0.15, 0.0, 0.05]),
            },
            input("speed", "Speed", Wide(1), 3.0),
            input("gust", "Size of gusts", Wide(1), 8.0),
            input("flutter", "Flutter", Wide(1), 0.01),
        ],
        outputs: &[output(
            "out",
            "Way",
            Wide(3),
            "wind(at, {high}, {blows}, {speed}, {gust}, {flutter})",
        )],
        needs: &["noise", "thing", "wind"],
        ..NODE
    },
    math(
        "join",
        "Join",
        "Several numbers in one",
        &[
            input("x", "X", Wide(1), 0.0),
            input("y", "Y", Wide(1), 0.0),
            input("z", "Z", Wide(1), 0.0),
        ],
        &[
            output("two", "X Y", Wide(2), "vec2f({x}, {y})"),
            output("three", "X Y Z", Wide(3), "vec3f({x}, {y}, {z})"),
        ],
    ),
    math(
        "split",
        "Split",
        "The parts of a direction or a colour",
        &[input("a", "A", Wide(3), 0.0)],
        &[
            output("x", "X", Wide(1), "{a}.x"),
            output("y", "Y", Wide(1), "{a}.y"),
            output("z", "Z", Wide(1), "{a}.z"),
        ],
    ),
    NodeKind {
        key: "tile",
        name: "Move and repeat",
        group: "Coordinates",
        about: "Coordinates that repeat more often and are moved",
        inputs: &[
            UV,
            input("times", "Times", Wide(2), 1.0),
            input("by", "Moved by", Wide(2), 0.0),
        ],
        outputs: &[output(
            "out",
            "Coordinates",
            Wide(2),
            "{uv} * {times} + {by}",
        )],
        ..NODE
    },
    NodeKind {
        key: "turn",
        name: "Turn",
        group: "Coordinates",
        about: "Coordinates that are turned round a point, by so many rounds",
        inputs: &[
            UV,
            input("rounds", "Rounds", Wide(1), 0.0),
            input("middle", "Round", Wide(2), 0.5),
        ],
        outputs: &[output(
            "out",
            "Coordinates",
            Wide(2),
            "mat2x2f({it}.x, -{it}.y, {it}.y, {it}.x) * ({uv} - {middle}) + {middle}",
        )],
        body: "vec2f(cos({rounds} * 6.2831853), sin({rounds} * 6.2831853))",
        ..NODE
    },
    NodeKind {
        key: "rim",
        name: "Rim",
        group: "Patterns",
        about: "0 where one looks straight at the surface and 1 at its outline",
        inputs: &[
            from("normal", "Normal", Wide(3), "at.normal"),
            input("power", "Narrow", Wide(1), 5.0),
        ],
        outputs: &[output(
            "out",
            "Number",
            Wide(1),
            "pow(1.0 - clamp(dot({normal}, at.eye), 0.0, 1.0), max({power}, 0.0))",
        )],
        ..NODE
    },
    NodeKind {
        key: "noise",
        name: "Noise",
        group: "Patterns",
        about: "Soft spots without order, from 0 to 1. With more layers it gets finer ones too",
        inputs: &[
            from("place", "Place", Wide(3), "at.world"),
            input("size", "Size", Wide(1), 1.0),
            input("layers", "Layers", Wide(1), 3.0),
        ],
        outputs: &[output(
            "out",
            "Number",
            Wide(1),
            "noise({place} * over1({size}), {layers})",
        )],
        corner: Corner::Calls("noise(", "noise_still("),
        needs: &["divide", "noise"],
        ..NODE
    },
    NodeKind {
        key: "cells",
        name: "Cells",
        group: "Patterns",
        about: "Cells as of stones or scales: how far their middle and their edge are, and a number of each",
        inputs: &[
            from("place", "Place", Wide(3), "at.world"),
            input("size", "Size", Wide(1), 1.0),
        ],
        outputs: &[
            output("middle", "To the middle", Wide(1), "{it}.x"),
            output("edge", "To the edge", Wide(1), "{it}.y"),
            output("own", "Number of the cell", Wide(1), "{it}.z"),
        ],
        body: "stones({place} * over1({size}))",
        needs: &["divide", "noise", "cells"],
        ..NODE
    },
];

/// The kind with this key.
pub fn node_kind(key: &str) -> Option<&'static NodeKind> {
    NODES.iter().find(|kind| kind.key == key)
}
