//! What panels of gems are built with, so that they look like those of the editor: colours, icons,
//! and small controls. Everything else is [Astra](astra)'s own.

pub use crate::forms::{HIGH, head, named, row, title};
pub use crate::look::{
    AXES, BAR, CANVAS, CARD, CARE, CHOSEN, EDGE, FOUND, GO, HALT, Icon, IconText, LABEL, Pictured,
    SELECTED, TITLE, WAIT, WIRE, WRONG, hex, text, width,
};
pub use crate::parts::{button, changing, choice, colored, drawn, search};
pub use crate::rows::{found, ground, line};

/// Icons, by what they are for.
pub mod icons {
    pub use crate::look::{
        ADD, BIN, CHAIN, CLOSE, CODE, COPY, CROSS, DOWN, DUPLICATE, EFFECT, FEET, FILE, FIT, GRAPH,
        LEVEL, LIST, MARK, MODEL, MORE, MOVE, NEW, OPEN, PART, PAUSE, PERSON, PLAY, PLUS, REDO,
        RENAME, RESET, RIGHT, SAVE, SEARCH, SETTINGS, SLIDERS, STEP, STOP, TRASH, TURN, UNDO, UP,
        WARNING,
    };
}
