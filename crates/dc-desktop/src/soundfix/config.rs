//! The filter-chain configuration and the controls of a running filter, built only from checked
//! numbers, a parsed Bluetooth address and fixed text: nothing from the imported file or from a
//! device name is ever written into it.

use std::fmt::Write as _;

use super::profile::{FilterKind, Profile, decimal};
use super::response::{linear_millionths, safe_preamp};

/// The node apps are routed into.
pub(crate) const NODE: &str = "device-center.soundfix";
/// The node that plays the corrected sound into the headphones.
pub(crate) const OUT_NODE: &str = "device-center.soundfix.out";
/// What the system's sound settings call the filter.
const LABEL: &str = "device-center sound correction";

fn label(kind: FilterKind) -> &'static str {
    match kind {
        FilterKind::Peaking => "bq_peaking",
        FilterKind::LowShelf => "bq_lowshelf",
        FilterKind::HighShelf => "bq_highshelf",
    }
}

fn millionths(value: i64) -> String {
    format!("{}.{:06}", value / 1_000_000, (value % 1_000_000).abs())
}

/// `AA:BB:CC:DD:EE:FF`.
pub(crate) fn address_text(a: [u8; 6]) -> String {
    format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        a[0], a[1], a[2], a[3], a[4], a[5]
    )
}

/// The configuration `pipewire -c` runs. `profile.preamp` must already be the safe preamp.
pub(crate) fn config(profile: &Profile, address: [u8; 6]) -> String {
    let address = address_text(address);
    let mut nodes = format!(
        "          {{ type = builtin name = preamp label = linear control = {{ \"Mult\" = {} \"Add\" = 0.0 }} }}\n",
        millionths(linear_millionths(profile.preamp))
    );
    let mut links = String::new();
    let mut previous = "preamp".to_owned();
    for (number, f) in (1usize..).zip(&profile.filters) {
        let name = format!("f{number}");
        let _ = writeln!(
            nodes,
            "          {{ type = builtin name = {name} label = {} control = {{ \"Freq\" = {} \"Q\" = {} \"Gain\" = {} }} }}",
            label(f.kind),
            decimal(f.freq),
            decimal(f.q),
            decimal(f.gain),
        );
        let _ = writeln!(
            links,
            "          {{ output = \"{previous}:Out\" input = \"{name}:In\" }}"
        );
        previous = name;
    }
    format!(
        r#"# Written by device-center; removed when sound correction is turned off.
context.properties = {{ log.level = 0 }}
context.spa-libs = {{
    audio.convert.* = audioconvert/libspa-audioconvert
    support.*       = support/libspa-support
}}
context.modules = [
  {{ name = libpipewire-module-rt flags = [ ifexists nofail ] }}
  {{ name = libpipewire-module-protocol-native }}
  {{ name = libpipewire-module-client-node }}
  {{ name = libpipewire-module-adapter }}
  {{ name = libpipewire-module-filter-chain
    args = {{
      node.description = "{LABEL}"
      media.name = "{LABEL}"
      audio.channels = 2
      audio.position = [ FL FR ]
      filter.graph = {{
        nodes = [
{nodes}        ]
        links = [
{links}        ]
      }}
      capture.props = {{
        node.name = "{NODE}"
        media.class = Audio/Sink
        filter.smart = true
        filter.smart.name = "{NODE}"
        filter.smart.target = {{ api.bluez5.address = "{address}" }}
        priority.session = 0
        state.restore-props = false
      }}
      playback.props = {{
        node.name = "{OUT_NODE}"
        node.passive = true
        node.dont-fallback = true
        node.linger = true
        node.dont-move = true
        state.restore-props = false
        state.restore-target = false
      }}
    }}
  }}
]
"#
    )
}

/// The `pw-cli set-param … Props` value that sets the running filter to `profile`.
pub(crate) fn controls(profile: &Profile) -> String {
    let mut out = format!(
        "{{ params = [ \"preamp:Mult\" {}",
        millionths(linear_millionths(profile.preamp))
    );
    for (number, f) in (1usize..).zip(&profile.filters) {
        let _ = write!(out, " \"f{number}:Gain\" {}", decimal(f.gain));
    }
    out.push_str(" ] }");
    out
}

/// How many steps lead from the correction back to plain sound.
pub(crate) const RAMP_STEPS: i64 = 10;

/// The profiles to pass through before the filter is removed, so the level comes back up
/// gradually: the gains and the preamp shrink together to nothing, and no step passes 0 dB.
pub(crate) fn ramp(profile: &Profile) -> Vec<Profile> {
    let scale = |value: i64, left: i64| value.saturating_mul(left) / RAMP_STEPS;
    (0..RAMP_STEPS)
        .rev()
        .map(|left| {
            let mut step = profile.clone();
            step.preamp = scale(profile.preamp, left);
            for f in &mut step.filters {
                f.gain = scale(f.gain, left);
            }
            step.preamp = safe_preamp(&step).unwrap_or(profile.preamp);
            step
        })
        .collect()
}
