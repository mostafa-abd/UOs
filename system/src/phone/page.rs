//! A page for devices without any app.

use super::hub::Hub;

impl Hub {
    pub fn has_page(&self) -> bool {
        false
    }

    /// Whether this process has something to do.
    pub fn is_needed(&self) -> bool {
        self.store().is_needed() || self.is_watched() || self.has_page() || self.moves.lock().unwrap().iter().any(|moved| moved.is_moving())
    }
}
