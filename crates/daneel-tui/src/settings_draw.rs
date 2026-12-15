//! Boards 37–40's settings popup: its frame (D6a). The model is settings.rs.

use crate::settings::Settings;
use daneel_term::Frame;

impl Settings {
    /// The popup at this size.
    pub fn render(&self, w: usize, h: usize) -> Frame {
        let _ = self;
        Frame::new(w, h)
    }
}
