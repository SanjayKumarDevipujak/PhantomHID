pub mod mock;
pub mod uvc;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureMode {
    Mock,
    Uvc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalStatus {
    Active,
    NoSignal,
    BlackScreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MockScenario {
    BiosMenu,
    OsDesktop,
    HmiAlive,
    HmiFrozenOs,
    NoSignal,
    BlackScreen,
}

impl Default for MockScenario {
    fn default() -> Self {
        Self::BiosMenu
    }
}
