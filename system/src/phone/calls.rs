//! Phone calls on this computer.

use super::hub::Hub;
use super::store::Linked;
use crate::run::Answer;
use serde_json::Value;

impl Hub {
    /// Whether calls of this device can be taken here.
    pub fn answers_calls(&self, _: &Linked) -> bool {
        false
    }

    pub fn answer_call(&self, _: &str) -> Answer<Value> {
        Err("There is no call".into())
    }
}
