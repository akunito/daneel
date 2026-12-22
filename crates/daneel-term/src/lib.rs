//! The terminal: what a screen is made of, and how to get from one to the next. tmux is the only terminal there is.

mod ansi;
mod frame;
mod input;
mod table;
mod terminal;

pub use ansi::styled;
pub use frame::{
    BLANK, BOLD, Cell, DIM, Frame, ITALIC, REVERSE, Style, UNDERLINE, columns, draw, fits, is_rgb,
    path_fit, plain, rgb, set_plain,
};
pub use input::{Got, Input, Key, Mouse};
pub use terminal::{Event, Terminal};
