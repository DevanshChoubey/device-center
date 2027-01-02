use dc_core::input_keys::MediaKey;

use super::*;
use crate::input::find;

fn mouse() -> &'static Model {
    find(0x1532, 0x00AB).unwrap()
}

/// A whole map where every button is the left click. Synthetic.
fn backup() -> KeyBackup {
    let places = [1, 2, 3, 4, 5, 0x0F, 0x34, 0x35, 0x60, 9, 0x0A, 0x6A, 0x0E];
    let key = |layer| {
        places.map(|position| RawKey {
            layer,
            position,
            block: [1, 1, 1, 0, 0, 0, 0],
        })
    };
    let stored = Stored {
        layout: Layout::BasiliskV3Pro,
        profile: 1,
        keys: [key(0), key(1)].concat(),
        depths: Vec::new(),
        bytes: Vec::new(),
        left: Vec::new(),
        tried: Vec::new(),
        written: Vec::new(),
        unknown: Vec::new(),
        let_go: Vec::new(),
        tops: Vec::new(),
        cut_off: false,
        unfinished: Vec::new(),
    };
    stored.try_into().unwrap()
}

fn mute(backup: &mut KeyBackup, ms: i64) -> Result<(), NotChanged> {
    let now = Timestamp::from_millis(ms);
    let mute = KeyChange::Media(MediaKey::Mute);
    change(mouse(), 0, backup, KeyPosition(4), mute, now).map(|_| ())
}

#[test]
fn a_file_that_is_not_a_whole_map_is_refused() {
    let good = || Stored::from(backup());
    let mut missing = good();
    missing.keys.pop();
    let mut twice = good();
    twice.keys[3] = twice.keys[2];
    let mut more = good();
    more.keys.push(RawKey {
        layer: 0,
        position: 0x40,
        block: [0; 7],
    });
    let mut live = good();
    live.profile = 0;
    let mut far = good();
    far.profile = 6;
    let mut clickless = good();
    clickless.keys.iter_mut().for_each(|k| k.block = [0; 7]);
    let mut other = good();
    other.layout = Layout::Keyboard(2307);
    let mut wider = good();
    wider.layout = Layout::NagaPro;
    for bad in [missing, twice, more, live, far, clickless, other, wider] {
        assert_eq!(KeyBackup::try_from(bad), Err(NotChanged::BadBackup));
    }
}

#[test]
fn the_memory_rests_between_changes_and_has_a_daily_limit() {
    let mut backup = backup();
    assert_eq!(mute(&mut backup, 0), Ok(()));
    assert_eq!(mute(&mut backup, REST_MS - 1), Err(NotChanged::TooOften));
    for n in 1..100 {
        assert_eq!(mute(&mut backup, n * REST_MS), Ok(()), "{n}");
    }
    assert_eq!(mute(&mut backup, 200_000), Err(NotChanged::TooOften));
    // Putting it back is always possible.
    let now = Timestamp::from_millis(200_000);
    assert!(restore(mouse(), 0, &mut backup, now).is_ok());
    assert_eq!(mute(&mut backup, 200_000 + DAY_MS), Ok(()));
    assert_eq!(backup.written.len(), 1, "old writes are forgotten");
}

#[test]
fn a_clock_that_was_set_back_does_not_open_the_limit_or_block_for_ever() {
    let mut backup = backup();
    mute(&mut backup, 10 * DAY_MS).unwrap();
    for n in 0..99 {
        assert_eq!(mute(&mut backup, n * REST_MS), Ok(()));
    }
    assert_eq!(mute(&mut backup, 500_000), Err(NotChanged::TooOften));
}

#[test]
fn a_model_without_known_keys_is_refused() {
    let other = find(0x1532, 0x0043).unwrap();
    let receiver = find(0x3151, 0x5038).unwrap();
    for model in [other, receiver] {
        assert!(read(model, 0, (model.vendor, model.product)).is_none());
        let now = Timestamp::from_millis(0);
        let refused = change(model, 0, &mut backup(), KeyPosition(4), KeyChange::Off, now);
        assert_eq!(refused.err(), Some(NotChanged::Model));
        let refused = restore(model, 0, &mut backup(), now);
        assert_eq!(refused.err(), Some(NotChanged::Model));
    }
}
