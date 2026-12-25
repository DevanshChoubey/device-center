# The pictures of the front page

They come from the app itself, with made-up devices: no real name, address or serial number is in them. Window 1140 points wide, drawn at twice the
size. To make them again, save the code below as `crates/dc-app/tests/readme_shots.rs` (do not commit it), then:

```bash
SHOTS=/tmp/shots UPDATE_SNAPSHOTS=1 cargo test -p dc-app --features snapshots --test readme_shots
pngquant --quality=88-100 --speed 1 --ext .png --force /tmp/shots/*.png
optipng -o2 /tmp/shots/*.png
```

It needs a Vulkan driver; on a computer without a graphics card, `mesa-vulkan-drivers`.

```rust
#![cfg(feature = "snapshots")]
#![allow(clippy::unwrap_used, unused)]
mod rig;
use dc_app::route::{InputSub, Route};
use rig::inputs::*;
use rig::{Rig, Screen, ThemeMode};
use std::path::Path;

fn shot(rig: &mut Rig, name: &str) {
    let height = if name.starts_with("home") { 1120.0 } else { 1560.0 };
    rig.resize(2280.0, height, 2.0);
    rig.snapshot_in(Path::new(&std::env::var("SHOTS").unwrap()), name);
}
fn tmr() -> dc_api::input_devices::InputSnapshot {
    let mut s = keyboard();
    s.peripheral.name = Some("MonsGeek M1 V5 TMR".to_owned());
    s
}
fn ldac(rig: &mut Rig) {
    use dc_api::desktop::codec::{Codec, CodecReading, HeadsetCodec, Link, Offer};
    use dc_api::desktop::service::Event;
    let device = rig.device().id;
    let remote = rig.mock_desktop();
    let link = Link::Music(Codec::Ldac);
    let offered = vec![Offer::Named(Codec::Ldac), Offer::Named(Codec::Aac), Offer::Named(Codec::Sbc)];
    let headsets = std::collections::BTreeMap::from([(device, HeadsetCodec { link, offered })]);
    rig.desktop_says(&remote, Event::Codec { request: None, result: Ok(CodecReading { headsets }) });
    use dc_api::desktop::mic::{Headset, Keep, MicReading, Quality};
    let headset = Headset { muted: false, quality: Quality::Music };
    let headsets = std::collections::BTreeMap::from([(device, headset)]);
    let r = MicReading { headsets, keep: Keep::On, other_mic: true };
    rig.desktop_says(&remote, Event::Mic { request: None, result: Ok(r) });
}
fn name(what: &str, t: ThemeMode) -> String {
    format!("{what}-{}", if t == ThemeMode::Dark { "dark" } else { "light" })
}
fn home_shot(t: ThemeMode) {
    let mut r = home(&Fake::with(vec![mouse(), tmr()]), t);
    shot(&mut r, &name("home", t));
}
fn mouse_shot(t: ThemeMode) {
    let s = mouse_with_keys();
    let id = s.peripheral.id;
    let mut r = home(&Fake::with(vec![s, tmr()]), t);
    r.go(Route::Device(id));
    r.advance_ms(100);
    shot(&mut r, &name("mouse", t));
}
fn phones_shot(t: ThemeMode) {
    let mut r = home(&Fake::with(vec![mouse(), tmr()]), t);
    ldac(&mut r);
    r.show(Screen::Device);
    shot(&mut r, &name("headphones", t));
}
#[test] fn home_dark() { home_shot(ThemeMode::Dark) }
#[test] fn home_light() { home_shot(ThemeMode::Light) }
#[test] fn mouse_dark() { mouse_shot(ThemeMode::Dark) }
#[test] fn mouse_light() { mouse_shot(ThemeMode::Light) }
#[test] fn phones_dark() { phones_shot(ThemeMode::Dark) }
#[test] fn phones_light() { phones_shot(ThemeMode::Light) }
```
