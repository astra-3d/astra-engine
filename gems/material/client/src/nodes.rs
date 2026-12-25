//! The kinds of nodes. Each is only data: its inputs, and the WGSL that it becomes.

use Holds::{Fit, Look, Texture, Wide};

/// What goes through a port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// So many numbers, from 1 to 4. One number also fits where more are asked for.
    Wide(u8),
    /// As many numbers as the widest input of the node that also fits.
    Fit,
    /// A texture.
    Texture,
    /// Everything that a surface looks like at a place: colour, roughness, normal and the rest.
    Look,
}

/// What an input has without a link.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unlinked<'a> {
    /// This number in every part, or the one in the file.
    Number(f32),
    /// These numbers, or those in the file.
    Numbers(&'a [f32]),
    /// This WGSL, such as the texture coordinates of the mesh.
    Code(&'a str),
    /// It has to have a link.
    Nothing,
}

/// Something that goes into a node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input<'a> {
    /// What the file calls it.
    pub key: &'a str,
    /// What people see.
    pub name: &'a str,
    /// What fits.
    pub holds: Holds,
    /// What it is without a link.
    pub unlinked: Unlinked<'a>,
}

/// Something that comes out of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Output<'a> {
    /// What the file calls it.
    pub key: &'a str,
    /// What people see.
    pub name: &'a str,
    /// What it is.
    pub holds: Holds,
    /// WGSL. `{key}` is an input, `{it}` the [`body`](NodeKind::body).
    pub code: &'a str,
}

/// A kind of node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeKind<'a> {
    /// What the file calls it.
    pub key: &'a str,
    /// What people see.
    pub name: &'a str,
    /// The group in the menu.
    pub group: &'a str,
    /// What it does, in a sentence.
    pub about: &'a str,
    /// What goes in.
    pub inputs: &'a [Input<'a>],
    /// What comes out.
    pub outputs: &'a [Output<'a>],
    /// WGSL that is worked out once for all outputs, or nothing.
    pub body: &'a str,
    /// The body for coordinates that jump from pixel to pixel, or nothing if it is the same.
    /// `{smooth}` are those of the input `uv` without jumps.
    pub jumps: &'a str,
    /// What an output with two numbers is without jumps, if the node makes some.
    pub smooth: &'a str,
    /// How it works where corners are moved.
    pub corner: Corner,
    /// The names of the functions in `library.wgsl` that it calls.
    pub needs: &'a [&'static str],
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
    /// The same as something that goes on, to be mixed with others.
    Look,
    /// What another graph puts in that uses this one, called by the value `name`.
    Taken,
    /// What another graph gets from this one, called by the value `name`.
    Given,
    /// Another graph, from the file in its value `file`.
    Part,
    /// WGSL, from the file in its value `file`.
    Code,
    /// What brushes have put on the thing.
    Paint,
    /// One of its two inputs, as its value `on` says.
    Switch,
    /// The input for the quality that the game has now.
    Quality,
}

const NODE: NodeKind<'static> = NodeKind {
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

const fn input(key: &'static str, name: &'static str, holds: Holds, number: f32) -> Input<'static> {
    let unlinked = Unlinked::Number(number);
    Input {
        key,
        name,
        holds,
        unlinked,
    }
}

const fn from(
    key: &'static str,
    name: &'static str,
    holds: Holds,
    code: &'static str,
) -> Input<'static> {
    let unlinked = Unlinked::Code(code);
    Input {
        key,
        name,
        holds,
        unlinked,
    }
}

const fn output(
    key: &'static str,
    name: &'static str,
    holds: Holds,
    code: &'static str,
) -> Output<'static> {
    Output {
        key,
        name,
        holds,
        code,
    }
}

const UV: Input<'static> = from("uv", "Coordinates", Wide(2), "at.uv");
const TEXTURE: Input<'static> = Input {
    key: "texture",
    name: "Texture",
    holds: Texture,
    unlinked: Unlinked::Nothing,
};
const NORMAL: Input<'static> = from("normal", "Normal", Wide(3), "at.normal");
/// What a surface begins with. Links to the other inputs change it.
const LOOK: Input<'static> = Input {
    key: "look",
    name: "Look",
    holds: Look,
    unlinked: Unlinked::Nothing,
};
const COLOR: Input<'static> = Input {
    key: "color",
    name: "Colour",
    holds: Wide(3),
    unlinked: Unlinked::Numbers(&[0.8, 0.8, 0.8]),
};
const ROUGHNESS: Input<'static> = input("roughness", "Roughness", Wide(1), 0.7);
const METALLIC: Input<'static> = input("metallic", "Metal", Wide(1), 0.0);
const LIGHT: Input<'static> = input("light", "Own light", Wide(3), 0.0);
const OPACITY: Input<'static> = input("opacity", "Opacity", Wide(1), 1.0);
// These are only for see-through ones.
const THROUGH: Input<'static> = input("through", "Lets through", Wide(3), 0.0);
const BEND: Input<'static> = input("bend", "Bends light", Wide(1), 0.0);
const THICK: Input<'static> = input("thick", "Metres thick", Wide(1), 0.1);
const BLUR: Input<'static> = input("blur", "Blurs", Wide(1), 0.0);
/// These only cost something in materials that use them.
const COAT: Input<'static> = input("coat", "Varnish", Wide(1), 0.0);
const COAT_ROUGHNESS: Input<'static> =
    input("coat_roughness", "Roughness of varnish", Wide(1), 0.05);
const COAT_NORMAL: Input<'static> = from("coat_normal", "Normal of varnish", Wide(3), "at.normal");
const FUZZ: Input<'static> = input("fuzz", "Fuzz", Wide(3), 0.0);
const FUZZ_ROUGHNESS: Input<'static> = input("fuzz_roughness", "Roughness of fuzz", Wide(1), 0.5);
const STRETCH: Input<'static> = input("stretch", "Stretched shine", Wide(1), 0.0);
/// Rings round the axis that goes up, as something turned on a lathe has.
const SCRATCHES: Input<'static> = from(
    "scratches",
    "Along scratches",
    Wide(3),
    "cross(from_own(at.thing, vec3f(0.0, 1.0, 0.0)), at.normal)",
);
const INSIDE: Input<'static> = input("inside", "Light inside", Wide(3), 0.0);
const THIN: Input<'static> = input("thin", "Thin as a leaf", Wide(1), 0.0);
/// The parts of a colour of a texture.
const SAMPLED: &[Output<'static>] = &[
    output("color", "Colour", Wide(3), "{it}.rgb"),
    output("red", "Red", Wide(1), "{it}.r"),
    output("green", "Green", Wide(1), "{it}.g"),
    output("blue", "Blue", Wide(1), "{it}.b"),
    output("alpha", "Opacity", Wide(1), "{it}.a"),
];
const A: Input<'static> = input("a", "A", Fit, 0.0);
const B: Input<'static> = input("b", "B", Fit, 0.0);

/// A node of the group "Numbers" with one output that is as wide as its inputs.
const fn math(
    key: &'static str,
    name: &'static str,
    about: &'static str,
    inputs: &'static [Input<'static>],
    outputs: &'static [Output<'static>],
) -> NodeKind<'static> {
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
    outputs: &'static [Output<'static>],
) -> NodeKind<'static> {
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

/// Nodes whose outputs a graph can give names, as values with the keys of the outputs.
pub(crate) const PAINT_NODE: &str = "paint";
pub(crate) const LAND_NODE: &str = "land";

/// All kinds, in the order of the menu.
pub const NODES: &[NodeKind<'static>] = &[
    NodeKind {
        key: "surface",
        name: "Surface",
        group: "Result",
        about: "How the surface looks. A graph has one of these",
        inputs: &[
            LOOK,
            COLOR,
            ROUGHNESS,
            METALLIC,
            NORMAL,
            LIGHT,
            OPACITY,
            COAT,
            COAT_ROUGHNESS,
            COAT_NORMAL,
            FUZZ,
            FUZZ_ROUGHNESS,
            STRETCH,
            SCRATCHES,
            INSIDE,
            THIN,
            THROUGH,
            BEND,
            THICK,
            BLUR,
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
        key: "least",
        name: "Smaller one",
        group: "Numbers",
        about: "A or B, whichever is smaller",
        inputs: &[A, B],
        outputs: &[output("out", "Result", Fit, "min({a}, {b})")],
        ..NODE
    },
    NodeKind {
        key: "most",
        name: "Larger one",
        group: "Numbers",
        about: "A or B, whichever is larger",
        inputs: &[A, B],
        outputs: &[output("out", "Result", Fit, "max({a}, {b})")],
        ..NODE
    },
    NodeKind {
        key: "floor",
        name: "Whole number",
        group: "Numbers",
        about: "The whole number below A, such as for steps",
        inputs: &[A],
        outputs: &[output("out", "Result", Fit, "floor({a})")],
        ..NODE
    },
    NodeKind {
        key: "round",
        name: "Round",
        group: "Numbers",
        about: "The nearest whole number",
        inputs: &[A],
        outputs: &[output("out", "Result", Fit, "floor({a} + 0.5)")],
        ..NODE
    },
    NodeKind {
        key: "rest",
        name: "Rest",
        group: "Numbers",
        about: "What is left if A is divided by B, never below 0. It begins again after every B",
        inputs: &[A, input("b", "B", Fit, 1.0)],
        outputs: &[output(
            "out",
            "Result",
            Fit,
            "({a} - {b} * floor({a} * over({b})))",
        )],
        needs: &["divide"],
        ..NODE
    },
    NodeKind {
        key: "root",
        name: "Square root",
        group: "Numbers",
        about: "The number that gives A if multiplied with itself. A below 0 counts as 0",
        inputs: &[A],
        outputs: &[output("out", "Result", Fit, "sqrt(max({a}, {a} * 0.0))")],
        ..NODE
    },
    NodeKind {
        key: "cosine",
        name: "Cosine",
        group: "Numbers",
        about: "A wave from -1 to 1 that begins at 1",
        inputs: &[A],
        outputs: &[output("out", "Result", Fit, "cos({a})")],
        ..NODE
    },
    NodeKind {
        key: "angle",
        name: "Angle",
        group: "Numbers",
        about: "The direction of X and Y as a part of a round, from 0 to 1",
        inputs: &[input("x", "X", Wide(1), 1.0), input("y", "Y", Wide(1), 0.0)],
        outputs: &[output(
            "out",
            "Result",
            Wide(1),
            "fract(atan2({y}, select({x}, 1e-20, {x} == 0.0 && {y} == 0.0)) / 6.2831853)",
        )],
        ..NODE
    },
    NodeKind {
        key: "sign",
        name: "Sign",
        group: "Numbers",
        about: "1 above 0, -1 below, and 0 for 0",
        inputs: &[A],
        outputs: &[output("out", "Result", Fit, "sign({a})")],
        ..NODE
    },
    NodeKind {
        key: "range",
        name: "Fit into a range",
        group: "Numbers",
        about: "What goes from From to To, made to go from Least to Most",
        inputs: &[
            A,
            input("from", "From", Fit, 0.0),
            input("to", "To", Fit, 1.0),
            input("least", "Least", Fit, 0.0),
            input("most", "Most", Fit, 1.0),
        ],
        outputs: &[output(
            "out",
            "Result",
            Fit,
            "mix({least}, {most}, clamp(({a} - {from}) * over({to} - {from}), {a} * 0.0, {a} * 0.0 + 1.0))",
        )],
        needs: &["divide"],
        ..NODE
    },
    NodeKind {
        key: "if",
        name: "If larger",
        group: "Numbers",
        about: "One of two values: Then if A is larger than B, and Else if not. Both are worked out",
        inputs: &[
            input("a", "A", Wide(1), 0.0),
            input("b", "B", Wide(1), 0.5),
            input("then", "Then", Fit, 1.0),
            input("else", "Else", Fit, 0.0),
        ],
        outputs: &[output(
            "out",
            "Result",
            Fit,
            "select({else}, {then}, {a} > {b})",
        )],
        ..NODE
    },
    NodeKind {
        key: "cross",
        name: "At right angles",
        group: "Directions",
        about: "The direction that is at right angles to both",
        inputs: &[input("a", "A", Wide(3), 0.0), input("b", "B", Wide(3), 0.0)],
        outputs: &[output("out", "Direction", Wide(3), "cross({a}, {b})")],
        ..NODE
    },
    NodeKind {
        key: "mirror",
        name: "Mirror",
        group: "Directions",
        about: "A direction as a surface sends it back",
        inputs: &[
            from("a", "A", Wide(3), "-at.eye"),
            from("normal", "Normal", Wide(3), "at.normal"),
        ],
        outputs: &[output(
            "out",
            "Direction",
            Wide(3),
            "reflect({a}, {normal})",
        )],
        ..NODE
    },
    NodeKind {
        key: "length",
        name: "Length",
        group: "Directions",
        about: "How long a direction is, or how far a place is from the middle",
        inputs: &[input("a", "A", Wide(3), 0.0)],
        outputs: &[output("out", "Length", Wide(1), "length({a})")],
        ..NODE
    },
    NodeKind {
        key: "distance",
        name: "Distance",
        group: "Directions",
        about: "How far two places are from each other",
        inputs: &[
            from("a", "A", Wide(3), "at.world"),
            input("b", "B", Wide(3), 0.0),
        ],
        outputs: &[output("out", "Distance", Wide(1), "distance({a}, {b})")],
        ..NODE
    },
    NodeKind {
        key: "turn-round",
        name: "Turn round an axis",
        group: "Directions",
        about: "A direction or a place that is turned round an axis, by so many rounds",
        inputs: &[
            from("a", "A", Wide(3), "at.own"),
            Input {
                key: "axis",
                name: "Axis",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[0.0, 1.0, 0.0]),
            },
            input("rounds", "Rounds", Wide(1), 0.0),
        ],
        outputs: &[output(
            "out",
            "Result",
            Wide(3),
            "turned_round({a}, {axis}, {rounds})",
        )],
        needs: &["direction", "turned"],
        ..NODE
    },
    NodeKind {
        key: "gray",
        name: "Less colour",
        group: "Colours",
        about: "A colour that gets gray, as far as Part says",
        inputs: &[
            Input {
                key: "color",
                name: "Colour",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[0.8, 0.8, 0.8]),
            },
            input("part", "Part", Wide(1), 1.0),
        ],
        outputs: &[output(
            "out",
            "Colour",
            Wide(3),
            "mix({color}, vec3f(dot({color}, vec3f(0.2126, 0.7152, 0.0722))), {part})",
        )],
        ..NODE
    },
    NodeKind {
        key: "hue",
        name: "Turn colours",
        group: "Colours",
        about: "Red becomes green and then blue: all colours go on by so many rounds",
        inputs: &[
            Input {
                key: "color",
                name: "Colour",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[0.8, 0.2, 0.2]),
            },
            input("rounds", "Rounds", Wide(1), 0.0),
        ],
        outputs: &[output(
            "out",
            "Colour",
            Wide(3),
            "max(turned_round({color}, vec3f(1.0), {rounds}), vec3f())",
        )],
        needs: &["direction", "turned"],
        ..NODE
    },
    NodeKind {
        key: "contrast",
        name: "Contrast",
        group: "Colours",
        about: "What is brighter than Middle gets brighter, and the rest darker",
        inputs: &[
            input("a", "A", Fit, 0.5),
            input("much", "Contrast", Wide(1), 1.0),
            input("middle", "Middle", Wide(1), 0.5),
        ],
        outputs: &[output(
            "out",
            "Result",
            Fit,
            "max(({a} - {middle}) * {much} + {middle}, {a} * 0.0)",
        )],
        ..NODE
    },
    NodeKind {
        key: "blend",
        name: "Blend colours",
        group: "Colours",
        about: "Two colours in one of the ways that painting programs have",
        inputs: &[
            Input {
                key: "below",
                name: "Below",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[0.5, 0.5, 0.5]),
            },
            Input {
                key: "above",
                name: "Above",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[0.5, 0.5, 0.5]),
            },
        ],
        outputs: &[
            output(
                "screen",
                "Screen",
                Wide(3),
                "(1.0 - (1.0 - saturate({below})) * (1.0 - saturate({above})))",
            ),
            output("overlay", "Overlay", Wide(3), "overlaid({below}, {above})"),
            output("soft", "Soft light", Wide(3), "softly({below}, {above})"),
            output("darker", "Darker one", Wide(3), "min({below}, {above})"),
            output("lighter", "Lighter one", Wide(3), "max({below}, {above})"),
            output("apart", "Difference", Wide(3), "abs({below} - {above})"),
            output(
                "dodge",
                "Dodge",
                Wide(3),
                "saturate(saturate({below}) / max(1.0 - saturate({above}), vec3f(0.001)))",
            ),
            output(
                "burn",
                "Burn",
                Wide(3),
                "(1.0 - saturate((1.0 - saturate({below})) / max(saturate({above}), vec3f(0.001))))",
            ),
        ],
        needs: &["blends"],
        ..NODE
    },
    NodeKind {
        key: "ramp",
        name: "Colour ramp",
        group: "Colours",
        about: "Four colours one after the other, for a number from 0 to 1",
        inputs: &[
            input("part", "Part", Wide(1), 0.5),
            Input {
                key: "first",
                name: "First",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[0.0, 0.0, 0.0]),
            },
            Input {
                key: "second",
                name: "Second",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[0.33, 0.33, 0.33]),
            },
            Input {
                key: "third",
                name: "Third",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[0.66, 0.66, 0.66]),
            },
            Input {
                key: "fourth",
                name: "Fourth",
                holds: Wide(3),
                unlinked: Unlinked::Numbers(&[1.0, 1.0, 1.0]),
            },
            input("second_at", "Second is at", Wide(1), 0.33),
            input("third_at", "Third is at", Wide(1), 0.66),
        ],
        outputs: &[output(
            "out",
            "Colour",
            Wide(3),
            "ramp({part}, {first}, {second}, {third}, {fourth}, {second_at}, {third_at})",
        )],
        needs: &["ramp"],
        ..NODE
    },
    NodeKind {
        key: "flow",
        name: "Move on",
        group: "Coordinates",
        about: "Coordinates that go on by themselves, so much in each second",
        inputs: &[
            UV,
            Input {
                key: "speed",
                name: "In a second",
                holds: Wide(2),
                unlinked: Unlinked::Numbers(&[0.1, 0.0]),
            },
        ],
        outputs: &[output(
            "out",
            "Coordinates",
            Wide(2),
            "{uv} + fract({speed} * at.time)",
        )],
        ..NODE
    },
    NodeKind {
        key: "polar",
        name: "Round a point",
        group: "Coordinates",
        about: "How far from a point, and at which part of a round. For rings, rays and dials",
        inputs: &[UV, input("middle", "Round", Wide(2), 0.5)],
        outputs: &[
            output("out", "Coordinates", Wide(2), "vec2f({it}.y, {it}.x)"),
            output("far", "How far", Wide(1), "{it}.x"),
            output("angle", "Part of a round", Wide(1), "{it}.y"),
        ],
        body: "polar({uv} - {middle})",
        needs: &["polar"],
        ..NODE
    },
    NodeKind {
        key: "frames",
        name: "Film of pictures",
        group: "Coordinates",
        about: "Coordinates of one picture after the other, for a texture that has many beside each other",
        inputs: &[
            UV,
            input("across", "Pictures across", Wide(1), 4.0),
            input("down", "Pictures down", Wide(1), 4.0),
            from("number", "Number of the picture", Wide(1), "at.time * 12.0"),
        ],
        outputs: &[output(
            "out",
            "Coordinates",
            Wide(2),
            "(fract({uv}) + vec2f({it}, floor({number} / max({across}, 1.0)) - max({down}, 1.0) * floor(floor({number} / max({across}, 1.0)) / max({down}, 1.0)))) / max(vec2f({across}, {down}), vec2f(1.0))",
        )],
        body: "floor({number}) - max({across}, 1.0) * floor(floor({number}) / max({across}, 1.0))",
        ..NODE
    },
    NodeKind {
        key: "in-picture",
        name: "Place in the picture",
        group: "Known",
        about: "Where the pixel is in the picture: 0 at the left and at the top, and 1 on the other side",
        inputs: &[],
        outputs: &[output("out", "Coordinates", Wide(2), "in_picture(at)")],
        ..NODE
    },
    NodeKind {
        key: "sun",
        name: "Sun",
        group: "Known",
        about: "Where the sun is, its colour, and the light of the sky",
        inputs: &[],
        outputs: &[
            output("out", "To the sun", Wide(3), "sun_way()"),
            output("color", "Colour", Wide(3), "sun_light()"),
            output("sky", "Light of the sky", Wide(3), "sky_light()"),
        ],
        ..NODE
    },
    NodeKind {
        key: "far",
        name: "Fade far away",
        group: "Known",
        about: "0 up to From metres from the camera, and 1 from To on",
        inputs: &[
            input("from", "From", Wide(1), 10.0),
            input("to", "To", Wide(1), 30.0),
        ],
        outputs: &[output(
            "out",
            "Number",
            Wide(1),
            "smoothstep({from}, max({to}, {from} + 0.001), at.far)",
        )],
        ..NODE
    },
    NodeKind {
        key: "grain",
        name: "Fine grain",
        group: "Known",
        about: "1 for as many pixels as Part says and 0 for the others, evenly mixed. Lead it to the opacity of a surface with holes, and that fades",
        inputs: &[input("part", "Part", Wide(1), 0.5)],
        outputs: &[output(
            "out",
            "Number",
            Wide(1),
            "step(pixel_noise(at), {part} * 1.001 - 0.0005)",
        )],
        needs: &["grain"],
        corner: Corner::Never,
        ..NODE
    },
    NodeKind {
        key: "checker",
        name: "Checkers",
        group: "Patterns",
        about: "0 and 1 in turn, as on a chess board. Far away it is gray and does not flicker",
        inputs: &[UV, input("times", "Times", Wide(2), 8.0)],
        outputs: &[output(
            "out",
            "Number",
            Wide(1),
            "checkers({uv} * {times}, {smooth} * {times})",
        )],
        needs: &["checkers"],
        corner: Corner::Never,
        ..NODE
    },
    NodeKind {
        key: "bricks",
        name: "Bricks",
        group: "Patterns",
        about: "A wall of bricks without a texture: where the bricks are, a number of each, and coordinates on it",
        inputs: &[
            UV,
            Input {
                key: "times",
                name: "Bricks",
                holds: Wide(2),
                unlinked: Unlinked::Numbers(&[4.0, 8.0]),
            },
            input("gap", "Gap", Wide(1), 0.05),
            input("shift", "Every second row moved by", Wide(1), 0.5),
        ],
        outputs: &[
            output("out", "Brick", Wide(1), "{it}.x"),
            output("own", "Number of the brick", Wide(1), "{it}.y"),
            output("uv", "Coordinates", Wide(2), "{it}.zw"),
        ],
        body: "brick_wall({uv} * {times}, {smooth} * {times}, {times}, {gap}, {shift})",
        needs: &["noise", "bricks"],
        corner: Corner::Never,
        ..NODE
    },
    NodeKind {
        key: "switch",
        name: "Switch",
        group: "Choices",
        about: "One of two values. The other is not in the shader and costs nothing",
        inputs: &[input("yes", "On", Fit, 1.0), input("no", "Off", Fit, 0.0)],
        outputs: &[output("out", "Result", Fit, "")],
        role: Role::Switch,
        ..NODE
    },
    NodeKind {
        key: "quality",
        name: "By quality",
        group: "Choices",
        about: "What a game with low, medium or high quality gets. The others are not in the shader and cost nothing",
        inputs: &[
            input("low", "Low", Fit, 0.0),
            input("medium", "Medium", Fit, 0.5),
            input("high", "High", Fit, 1.0),
        ],
        outputs: &[output("out", "Result", Fit, "")],
        role: Role::Quality,
        ..NODE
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
    NodeKind {
        key: "look",
        name: "Look",
        group: "Layers",
        about: "How a surface looks, to be mixed with others. With a link to its first input, it changes only what else has one",
        inputs: &[
            LOOK,
            COLOR,
            ROUGHNESS,
            METALLIC,
            NORMAL,
            LIGHT,
            OPACITY,
            COAT,
            COAT_ROUGHNESS,
            COAT_NORMAL,
            FUZZ,
            FUZZ_ROUGHNESS,
            STRETCH,
            SCRATCHES,
            INSIDE,
            THIN,
            THROUGH,
            BEND,
            THICK,
            BLUR,
        ],
        outputs: &[output("out", "Look", Look, "")],
        role: Role::Look,
        ..NODE
    },
    NodeKind {
        key: "layers",
        name: "One over the other",
        group: "Layers",
        about: "One look over another one, as much as a number from 0 to 1 says",
        inputs: &[
            Input {
                key: "below",
                name: "Below",
                ..LOOK
            },
            Input {
                key: "above",
                name: "Above",
                ..LOOK
            },
            input("part", "How much", Wide(1), 0.5),
        ],
        outputs: &[output(
            "out",
            "Look",
            Look,
            "laid({below}, {above}, {part})",
        )],
        needs: &["layers"],
        ..NODE
    },
    NodeKind {
        key: "by-height",
        name: "By height",
        group: "Layers",
        about: "How much of a layer is seen if it fills the low places first, as sand between stones",
        inputs: &[
            input("part", "How much", Wide(1), 0.5),
            input("below", "Height below", Wide(1), 0.5),
            input("above", "Height above", Wide(1), 0.5),
            input("soft", "Soft", Wide(1), 0.1),
        ],
        outputs: &[output(
            "out",
            "How much",
            Wide(1),
            "by_height({part}, {below}, {above}, {soft})",
        )],
        needs: &["layers"],
        ..NODE
    },
    NodeKind {
        key: "look-parts",
        name: "Out of a look",
        group: "Layers",
        about: "The colour, roughness and the rest of a look",
        inputs: &[LOOK],
        outputs: &[
            output("color", "Colour", Wide(3), "{look}.color"),
            output("roughness", "Roughness", Wide(1), "{look}.roughness"),
            output("metallic", "Metal", Wide(1), "{look}.metallic"),
            output("normal", "Normal", Wide(3), "{look}.normal"),
            output("light", "Own light", Wide(3), "{look}.light"),
            output("opacity", "Opacity", Wide(1), "{look}.opacity"),
            output("through", "Lets through", Wide(3), "{look}.through"),
        ],
        ..NODE
    },
    NodeKind {
        key: LAND_NODE,
        name: "Land",
        group: "Layers",
        about: "How much there is of each layer of the land, such as grass and rock, from 0 to 1. Things that are no land have only the first",
        outputs: &[
            output("first", "First", Wide(1), "at.layers_1.x"),
            output("second", "Second", Wide(1), "at.layers_1.y"),
            output("third", "Third", Wide(1), "at.layers_1.z"),
            output("fourth", "Fourth", Wide(1), "at.layers_1.w"),
            output("fifth", "Fifth", Wide(1), "at.layers_2.x"),
            output("sixth", "Sixth", Wide(1), "at.layers_2.y"),
            output("seventh", "Seventh", Wide(1), "at.layers_2.z"),
            output("eighth", "Eighth", Wide(1), "at.layers_2.w"),
        ],
        ..NODE
    },
    NodeKind {
        key: PAINT_NODE,
        name: "Paint",
        group: "Layers",
        about: "What brushes have put on the thing: four kinds, each from 0 to 1. The panel Paint puts it there, and so can scripts",
        outputs: &[
            output("first", "First", Wide(1), "{it}.r"),
            output("second", "Second", Wide(1), "{it}.g"),
            output("third", "Third", Wide(1), "{it}.b"),
            output("fourth", "Fourth", Wide(1), "{it}.a"),
        ],
        needs: &["paint"],
        role: Role::Paint,
        ..NODE
    },
    NodeKind {
        key: "input",
        name: "Input",
        group: "Other files",
        about: "Numbers that a graph gets from another one that uses it. The value here is for when it gets none",
        outputs: &[output("out", "Numbers", Fit, "")],
        role: Role::Taken,
        ..NODE
    },
    NodeKind {
        key: "output",
        name: "Output",
        group: "Other files",
        about: "Something that other graphs get when they use this one",
        inputs: &[A],
        role: Role::Given,
        ..NODE
    },
    NodeKind {
        key: "part",
        name: "Another graph",
        group: "Other files",
        about: "Another graph of the project, or a whole material as a layer",
        role: Role::Part,
        ..NODE
    },
    NodeKind {
        key: "code",
        name: "Own WGSL",
        group: "Other files",
        about: "The last function of a WGSL file of the project",
        role: Role::Code,
        ..NODE
    },
];

/// Passes numbers on. These take the place of what is between graphs.
const fn passes(
    key: &'static str,
    inputs: &'static [Input<'static>],
    outputs: &'static [Output<'static>],
) -> NodeKind<'static> {
    NodeKind {
        key,
        inputs,
        outputs,
        ..NODE
    }
}

/// Kinds that nobody can add, and that no file has.
const HIDDEN: &[NodeKind<'static>] = &[
    passes(
        "as-1",
        &[input("a", "", Wide(1), 0.0)],
        &[output("out", "", Wide(1), "{a}")],
    ),
    passes(
        "as-2",
        &[input("a", "", Wide(2), 0.0)],
        &[output("out", "", Wide(2), "{a}")],
    ),
    passes(
        "as-3",
        &[input("a", "", Wide(3), 0.0)],
        &[output("out", "", Wide(3), "{a}")],
    ),
    passes(
        "as-4",
        &[input("a", "", Wide(4), 0.0)],
        &[output("out", "", Wide(4), "{a}")],
    ),
    passes(
        "as-texture",
        &[Input {
            key: "a",
            ..TEXTURE
        }],
        &[output("out", "", Texture, "{a}")],
    ),
    NodeKind {
        needs: &["shown"],
        ..passes(
            "shown",
            &[A],
            &[output("out", "", Wide(3), "shown{wide}({a})")],
        )
    },
];

/// The kind with this key.
pub fn node_kind(key: &str) -> Option<&'static NodeKind<'static>> {
    let mut all = NODES.iter().chain(HIDDEN);
    all.find(|kind| kind.key == key)
}
