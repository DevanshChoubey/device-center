//! Whether a model reports the hosts it is paired with, from the model table (rule A10), so a
//! front end can tell "not on this model" from "the device did not list it" without reading a
//! reason text (gap G123, ruling of the coordinator 2026-12-06).

use dc_protocol::sony::models::SONY_MODELS;

/// Whether `model` (a [`DeviceSnapshot::model`](crate::DeviceSnapshot::model)) reports its list
/// of paired hosts: `Some(true)` for a Sony model whose table entry has dual connection,
/// `Some(false)` for a Sony model without it, `None` for any other model, which this table does
/// not know (never a guess that it lacks the list).
#[must_use]
pub fn lists_paired_hosts(model: &str) -> Option<bool> {
    SONY_MODELS
        .iter()
        .find(|m| m.name == model)
        .map(|m| m.caps.dual_connection.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-upstream: deviceConfigs/WH-1000XM3.js (no dualConnection) and WH-1000XM4.js
    // (dualConnection.hasRoutingIndicator), BudsLink commit c7d169b.
    #[test]
    fn the_model_table_says_which_sony_models_list_their_hosts() {
        assert_eq!(lists_paired_hosts("WH-1000XM3"), Some(false));
        assert_eq!(lists_paired_hosts("WH-1000XM4"), Some(true));
    }

    // derived-doc: the ruling above: a model the table does not have is not known.
    #[test]
    fn an_unknown_model_is_not_known() {
        assert_eq!(lists_paired_hosts("Galaxy Buds Pro"), None);
        assert_eq!(lists_paired_hosts(""), None);
    }
}
