//! What panels of gems are built with, so that they look like those of the editor: colours, icons,
//! and small controls. Everything else is [Astra](astra)'s own.

pub use crate::forms::{HIGH, bar, head, named, over, plain, row, title};
pub use crate::inspector::color_field;
pub use crate::look::{
    AXES, BAR, CANVAS, CARD, CARE, CHOSEN, EDGE, FOUND, GO, HALT, Icon, IconText, LABEL, Pictured,
    SELECTED, TITLE, WAIT, WIRE, WRONG, hex, part, text, width,
};
pub use crate::parts::{button, changing, choice, colored, drawn, search};
pub use crate::rows::{found, ground, line};

/// Icons, by what they are for.
pub mod icons {
    pub use crate::look::{
        ADD, BIN, BRUSH, CAMERA, CHAIN, CLOSE, CODE, COPY, CROSS, DOWN, DUPLICATE, EFFECT, ERASER,
        EYE, FEET, FILE, FIT, GRAPH, HOLE, LEAF, LEVEL, LEVEL_GROUND, LIST, MARK, MODEL, MORE,
        MOUNTAINS, MOVE, NEW, NOISE, OPEN, PALETTE, PART, PAUSE, PERSON, PLANT, PLAY, PLUS, RAIN,
        RAMP, REDO, RENAME, RESET, RIGHT, ROAD, SAVE, SCENE, SEARCH, SETTINGS, SHOVEL, SLIDE,
        SLIDERS, SOUND, STAIRS, STAMP, STEP, STOP, SWAP, TRASH, TREE_ICON as TREE, TURN, UNDO, UP,
        WARNING, WATER, WAVES,
    };
}
