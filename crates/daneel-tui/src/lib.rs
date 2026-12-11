//! What is drawn in a terminal. The panel: the panes of every machine, to look through (`Panel` is all of it but the terminal). And the tab that shows one
//! of them.

mod model;
mod run;
mod tab;
mod view;

pub use model::{Own, Panel};
pub use run::run;
pub use tab::view;
