use crate::catalog::Shortcut;
use serde::{Deserialize, Serialize};

/// Complete view state sent to the existing panel process as one JSON line.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PanelData {
    pub entries: Vec<Shortcut>,
    pub app: String,
    pub prefix: String,
    pub visible: bool,
}
