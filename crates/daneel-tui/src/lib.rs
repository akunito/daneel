//! What is drawn in a terminal. The panel: the panes of every machine, to look through (`Panel` is all of it but the terminal). And the tab that shows one
//! of them. And the line that renames a tab.

// For the tests alone: the product is linted without cfg(test) too.
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        reason = "the test runner has the deadline"
    )
)]

#[cfg(test)]
mod batch_tests;
mod choose;
#[cfg(test)]
mod choose_tests;
mod cursor;
mod erase;
mod find;
mod fix;
#[cfg(test)]
mod folders_tests;
mod fuzzy;
#[cfg(test)]
mod group_menu_tests;
mod help;
mod model;
mod move_ask;
mod newsession;
mod palette;
mod peek;
#[cfg(test)]
mod project_tests;
#[cfg(test)]
mod props;
pub mod question;
mod recent;
mod rename;
mod rowmenu;
mod run;
mod same;
mod sendfile;
pub mod settings;
mod settings_draw;
mod setup;
mod tab;
pub mod unloaded;
mod view;

pub use daneel_client::utc_offset;
pub use fix::{Opened as FixOpened, popup as fix_popup};
pub use model::{Own, Panel, STATE_NAMES};
pub use newsession::{Dialog, Field as NewField, Offer, Seen, popup as new_popup};
pub use palette::{Kind, Palette, Run, Then as PaletteThen};
pub use peek::peek;
pub use recent::{Uses, load as load_uses, path as uses_path, save as save_uses};
pub use rename::{Done, Rename, rename, rename_group};
pub use run::set_settle;
pub use run::{palette, run};
pub use sendfile::popup as send_popup;
pub use setup::{Checked, Offered, Plan, Setup, popup as setup_popup};
pub use tab::view;
