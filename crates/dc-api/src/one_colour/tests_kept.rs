//! What counts as "before", with the app and `dcx` on one file, and when a put back may go out. Each test is a fault that
//! a review found on 2026-12-25. All devices are made up.

use std::collections::BTreeMap;

use dc_core::DeviceId;

use super::tests::{
    ALL, RED, agreed, back, device, dimmer, dims, lamp, named, now, on_disk, play, said, set,
    shows, start, words,
};
use super::*;
use crate::WriteOutcome;
use crate::input_devices::{
    Colour, InputField, InputSetting, InputSnapshot, InputState, Light, LightEffect,
};

const GREEN: Colour = Colour { r: 0, g: 255, b: 0 };
const BLUE: Colour = Colour { r: 0, g: 0, b: 255 };
const STATIC: LightEffect = LightEffect::Static;

fn lit(id: u8, colour: Colour) -> InputSnapshot {
    device(id, vec![(lamp(&ALL, true), shows(STATIC, Some(colour)))])
}

fn load(dir: &tempfile::TempDir) -> Kept {
    Kept::load(dir.path()).unwrap()
}

/// What putting back would send, one device after the other.
fn goes_back(devices: &mut [InputSnapshot], dir: &tempfile::TempDir) -> Vec<InputSetting> {
    on_disk(&mut back(&load(dir)), devices, dir.path())
}

/// V1: both programs loaded the file when it was empty.
#[test]
fn two_programs_on_one_file_lose_nothing_of_each_other() {
    let dir = tempfile::tempdir().unwrap();
    let mut all = vec![lit(1, RED), lit(2, GREEN)];
    let (mut app, mut dcx) = (
        start(Wish::Colour(BLUE), &all[..1], Kept::default()),
        start(Wish::Off, &all, Kept::default()),
    );
    on_disk(&mut app, &mut all, dir.path());
    on_disk(&mut dcx, &mut all, dir.path());
    assert_eq!(load(&dir).devices().len(), 2);
    // One that keeps nothing, begun when the file was empty, leaves the file.
    let mut nothing = start(Wish::Off, &all, Kept::default());
    assert_eq!(on_disk(&mut nothing, &mut all, dir.path()), []);
    // The app has one device to put back by its own copy, and the other stays kept.
    on_disk(&mut back(app.kept()), &mut all, dir.path());
    assert_eq!(all[0], lit(1, RED));
    assert_eq!(load(&dir).devices().len(), 1);
    assert_eq!(goes_back(&mut all, &dir), [shows(STATIC, Some(GREEN))]);
    assert_eq!((&all[1], load(&dir).is_empty()), (&lit(2, GREEN), true));
}

/// V1: many at the same moment. One that finds the lock taken tries again, as a person does.
#[test]
fn the_file_is_whole_when_many_write_at_once() {
    let dir = tempfile::tempdir().unwrap();
    std::thread::scope(|scope| {
        for id in 1..=8 {
            let dir = &dir;
            scope.spawn(move || {
                let mut own = vec![lit(id, RED)];
                for colour in [GREEN, BLUE, GREEN] {
                    loop {
                        let mut run = start(Wish::Colour(colour), &own, Kept::default());
                        on_disk(&mut run, &mut own, dir.path());
                        if run.count() == (1, 1) {
                            break;
                        }
                        assert!(words(&run)[0].contains("at this moment"));
                    }
                }
            });
        }
    });
    assert_eq!(load(&dir).devices().len(), 8);
    let mut all: Vec<_> = (1..=8).map(|id| lit(id, GREEN)).collect();
    assert_eq!(goes_back(&mut all, &dir).len(), 8);
    assert!(all.iter().zip(1..).all(|(d, id)| *d == lit(id, RED)));
}

/// Windows refuses a file for a moment while it is replaced: GitHub's Windows machine, 2026-12-26.
#[test]
fn the_file_is_read_while_it_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    on_disk(
        &mut start(Wish::Off, &[lit(1, RED)], Kept::default()),
        &mut [lit(1, RED)],
        dir.path(),
    );
    let mut kept = load(&dir);
    assert_eq!(kept.devices().len(), 1);
    let over = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                while !over.load(std::sync::atomic::Ordering::Relaxed) {
                    assert_eq!(Kept::load(dir.path()).map(|k| k.devices().len()), Ok(1));
                }
            });
        }
        let saved: Vec<_> = (0..60).map(|_| kept.save(dir.path())).collect();
        over.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(saved.iter().all(Result::is_ok), "{saved:?}");
    });
}

#[test]
fn a_refused_file_is_tried_again_but_not_for_ever() {
    use super::disk::patiently;
    use std::io::{Error, ErrorKind};
    use std::time::Duration;

    let refused = || Error::from(ErrorKind::PermissionDenied);
    let long = Duration::from_secs(60);
    let mut left = [Err(refused()), Err(Error::from_raw_os_error(32)), Ok(7)].into_iter();
    assert_eq!(patiently(long, || left.next().unwrap()).unwrap(), 7);
    // Anything else is an answer.
    let mut asked = 0;
    let missing = patiently(long, || {
        asked += 1;
        Err::<(), _>(Error::from(ErrorKind::NotFound))
    });
    assert_eq!(
        (missing.unwrap_err().kind(), asked),
        (ErrorKind::NotFound, 1)
    );
    let end = patiently(Duration::from_millis(20), || Err::<(), _>(refused()));
    assert_eq!(end.unwrap_err().kind(), ErrorKind::PermissionDenied);
    let mut asked = 0;
    let _ = patiently(Duration::ZERO, || {
        asked += 1;
        Err::<(), _>(refused())
    });
    assert_eq!(asked, 1);
}

/// Two runs at once, one step of each in turn, in every order that has them meet. Without a lock for the whole run, one
/// drops what the other has noted and not sent yet.
#[test]
fn only_one_program_at_a_time_sends() {
    for first_steps in 0..12 {
        let dir = tempfile::tempdir().unwrap();
        let mut all = vec![lit(1, RED)];
        let mut blue = start(Wish::Colour(BLUE), &all, Kept::default());
        on_disk(&mut blue, &mut all, dir.path());
        let mut runs = [
            start(Wish::Colour(GREEN), &all, load(&dir)),
            back(&load(&dir)),
        ];
        let mut stores = [(); 2].map(|()| Store::new(dir.path().to_owned()));
        let mut step = |n: usize, all: &mut Vec<InputSnapshot>| {
            let (run, store) = (&mut runs[n], &mut stores[n]);
            match run.due(all, now()) {
                Some(Do::Read(id)) => run.was_read(id, &Ok(()), all),
                Some(Do::Keep(edits)) => run.was_kept(store.edit(&edits)),
                Some(Do::Set(id, setting)) => {
                    set(&mut all[0], &setting);
                    run.answered(id, &Ok(WriteOutcome::Confirmed), all, now());
                }
                None => {
                    assert!(run.done());
                    store.end();
                }
            }
        };
        for _ in 0..first_steps {
            step(0, &mut all);
        }
        for n in [1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0] {
            step(n, &mut all);
        }
        let busy = runs
            .iter()
            .filter(|r| words(r)[0].contains("at this moment"));
        assert!(busy.count() <= 1);
        // Whatever came first: it is red, or red is kept.
        goes_back(&mut all, &dir);
        assert_eq!(all[0], lit(1, RED), "after {first_steps}");
    }
}

/// V4 and V9: what could not be kept is not replaced by a colour of ours, and is said.
#[test]
fn what_could_not_be_kept_is_named_and_never_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let wave = shows(LightEffect::Wave, None);
    let mut all = vec![device(
        1,
        vec![(lamp(&ALL, true), wave.clone()), (dimmer(), dims(0))],
    )];
    let blue = Wish::Colour(BLUE);
    let yes = agreed(blue, &all, &Kept::default());
    let mut run = Run::new(blue, &named(&all), &yes, Kept::default());
    assert_eq!(on_disk(&mut run, &mut all, dir.path()).len(), 2);
    let mut run = start(Wish::Colour(GREEN), &all, load(&dir));
    assert_eq!(on_disk(&mut run, &mut all, dir.path()).len(), 1);
    let mut again = back(&load(&dir));
    assert_eq!(on_disk(&mut again, &mut all, dir.path()), [dims(0)]);
    let told = "Brightness 0%, as before. Does not come back, because it could not be kept: a wave";
    assert_eq!(words(&again), [told]);
    assert!(!load(&dir).is_empty());

    // V3: such an effect came again, and the yes of the first run was for that one.
    set(&mut all[0], &wave);
    let mut run = Run::new(blue, &named(&all), &BTreeMap::new(), load(&dir));
    assert_eq!(on_disk(&mut run, &mut all, dir.path()), []);
    // It has what it had, so there is nothing left to say.
    assert_eq!(goes_back(&mut all, &dir), []);
    assert!(load(&dir).is_empty());
}

/// V3: the yes is for what was shown, not for whatever the device has at its turn.
#[test]
fn a_yes_is_for_the_effect_that_was_shown() {
    let unknown = |n| shows(LightEffect::Unknown(n), None);
    let mut all = vec![device(1, vec![(lamp(&ALL, true), unknown(17))])];
    let blue = Wish::Colour(BLUE);
    let yes = agreed(blue, &all, &Kept::default());
    set(&mut all[0], &unknown(18));
    let well = |_: &InputSetting| Ok(WriteOutcome::Confirmed);
    let mut run = Run::new(blue, &named(&all), &yes, Kept::default());
    assert_eq!(play(&mut run, &mut all, &well), []);
    set(&mut all[0], &unknown(17));
    let mut run = Run::new(blue, &named(&all), &yes, Kept::default());
    assert_eq!(play(&mut run, &mut all, &well).len(), 1);
}

/// V6: at the question it was asleep, so nobody could say that something else had changed it.
#[test]
fn a_change_that_nobody_was_told_of_is_not_undone() {
    let dir = tempfile::tempdir().unwrap();
    let mut all = vec![lit(1, RED), lit(2, RED)];
    let mut run = start(Wish::Colour(BLUE), &all, Kept::default());
    on_disk(&mut run, &mut all, dir.path());
    all[0].state = InputState::Off;
    let kept = load(&dir);
    assert!(all.iter().all(|d| changes_elsewhere(d, &kept).is_empty()));
    let mut run = back(&kept);
    all[0].state = InputState::On;
    set(&mut all[0], &shows(STATIC, Some(GREEN)));
    let sent = on_disk(&mut run, &mut all, dir.path());
    assert_eq!((sent.len(), run.count()), (1, (1, 2)));
    assert!(words(&run)[0].starts_with("Was changed elsewhere since: "));
    // Now it is shown, and the person agrees.
    let kept = load(&dir);
    let seen = [(all[0].peripheral.id, changes_elsewhere(&all[0], &kept))].into();
    let mut run = Run::back(kept, &named(&all[..1]), &seen);
    on_disk(&mut run, &mut all, dir.path());
    assert_eq!((all[0].clone(), load(&dir).is_empty()), (lit(1, RED), true));
}

/// V9: another model at the port of the one that was changed.
#[test]
fn another_model_at_the_same_place_gets_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut all = vec![lit(1, RED)];
    on_disk(
        &mut start(Wish::Colour(BLUE), &all, Kept::default()),
        &mut all,
        dir.path(),
    );
    let mut named_so = all.clone();
    named_so[0].peripheral.name = Some("Other board".to_owned());
    let mut numbered = all.clone();
    numbered[0].ids.1 ^= 1;
    for other in [&mut numbered, &mut named_so] {
        let mut run = back(&load(&dir));
        assert_eq!(on_disk(&mut run, other, dir.path()), []);
        assert_eq!(
            words(&run),
            ["Is not the device that was changed: that one is a Board 1"]
        );
        // With the same name and only another number it can be the same one by its cable: the person is asked.
        let asks = other[0].ids != all[0].ids;
        assert_eq!(may_be_same(other, &load(&dir)).len(), usize::from(asks));
        if asks {
            let mut run = start(Wish::Colour(GREEN), other, load(&dir));
            assert_eq!(on_disk(&mut run, other, dir.path()), []);
            continue;
        }
        // What it has itself is kept beside the other's.
        let mut run = start(Wish::Colour(GREEN), other, load(&dir));
        on_disk(&mut run, other, dir.path());
        assert_eq!(goes_back(other, &dir), [shows(STATIC, Some(BLUE))]);
    }
    assert_eq!(goes_back(&mut all, &dir), [shows(STATIC, Some(RED))]);
}

/// V9: the same mouse at another port shows our colour under another id.
#[test]
fn a_colour_of_ours_at_another_port_is_not_what_it_had() {
    let dir = tempfile::tempdir().unwrap();
    let mut all = vec![lit(1, RED)];
    let blue = Wish::Colour(BLUE);
    on_disk(
        &mut start(blue, &all, Kept::default()),
        &mut all,
        dir.path(),
    );
    let old = all[0].peripheral.id;
    all[0].peripheral.id = DeviceId::from_bytes([9; 16]);
    let green = Wish::Colour(GREEN);
    let mut run = start(green, &all, load(&dir));
    assert_eq!(on_disk(&mut run, &mut all, dir.path()), []);
    assert!(
        words(&run)[0].contains("at another port"),
        "{:?}",
        words(&run)
    );
    let yes = agreed(green, &all, &load(&dir));
    let mut run = Run::new(green, &named(&all), &yes, load(&dir));
    assert_eq!(on_disk(&mut run, &mut all, dir.path()).len(), 1);
    // Nothing goes back here, and at its first port everything does.
    assert_eq!(goes_back(&mut all, &dir), []);
    all[0].peripheral.id = old;
    // It shows green, which was set at the other port: that is said first.
    assert_eq!(goes_back(&mut all, &dir), []);
    let kept = load(&dir);
    let seen = [(old, changes_elsewhere(&all[0], &kept))].into();
    let mut run = Run::back(kept, &named(&all), &seen);
    let sent = on_disk(&mut run, &mut all, dir.path());
    assert_eq!(sent, [shows(STATIC, Some(RED))]);

    // Two boards alike, both with their own full brightness, are no reason to ask.
    let board = |id, percent| {
        let mut one = device(
            id,
            vec![
                (lamp(&ALL, true), shows(LightEffect::Spectrum, None)),
                (dimmer(), dims(percent)),
            ],
        );
        one.peripheral.name = Some("Twin".to_owned());
        one
    };
    let mut two = vec![board(1, 0), board(2, 100)];
    let mut run = start(blue, &two, Kept::default());
    play(&mut run, &mut two, &|_| Ok(WriteOutcome::Confirmed));
    let mut run = start(Wish::Off, &two, run.kept().clone());
    play(&mut run, &mut two, &|_| Ok(WriteOutcome::Confirmed));
    assert_eq!(run.count(), (2, 2));
}

/// V9: the person gives up what they were shown, and nothing that came after.
#[test]
fn what_was_kept_can_be_given_up() {
    let dir = tempfile::tempdir().unwrap();
    let mut all = vec![lit(1, RED), lit(2, RED)];
    let blue = Wish::Colour(BLUE);
    on_disk(
        &mut start(blue, &all[..1], Kept::default()),
        &mut all,
        dir.path(),
    );
    let shown = load(&dir);
    on_disk(
        &mut start(blue, &all[1..], Kept::default()),
        &mut all,
        dir.path(),
    );
    let left = Store::new(dir.path().to_owned())
        .edit(&[Edit::forget(shown)])
        .unwrap();
    assert_eq!(left.devices().len(), 1);
    assert_eq!(goes_back(&mut all, &dir).len(), 1);
    assert_eq!(all, [lit(1, BLUE), lit(2, RED)]);
}

/// V11: a brightness between two steps goes to the nearest, and that is not called what it was.
#[test]
fn the_nearest_brightness_is_called_the_nearest() {
    let dir = tempfile::tempdir().unwrap();
    let mut all = vec![device(1, vec![(dimmer(), dims(40))])];
    on_disk(
        &mut start(Wish::Off, &all, Kept::default()),
        &mut all,
        dir.path(),
    );
    let mut run = back(&load(&dir));
    assert_eq!(on_disk(&mut run, &mut all, dir.path()), [dims(50)]);
    assert_eq!(
        words(&run),
        ["Brightness 50%: the nearest to brightness 40%, which it had"]
    );
    // One that never changed is as before, and nothing else changed it.
    let mut all = vec![device(1, vec![(dimmer(), dims(40))])];
    let mut run = start(Wish::Off, &all, Kept::default());
    play(&mut run, &mut all, &|_| Ok(WriteOutcome::NotConfirmed));
    let mut run = back(run.kept());
    assert_eq!(
        play(&mut run, &mut all, &|_| Ok(WriteOutcome::Confirmed)),
        []
    );
    assert_eq!(words(&run), ["Brightness 40%, as before"]);
}

/// V12: many devices with many lights and many colours. The file can always be read again.
#[test]
fn the_file_never_grows_beyond_what_is_read() {
    use crate::input_devices::LightZone::{Below, Keys, Logo, Sides, Stages, Strip, Wheel, Whole};
    let dir = tempfile::tempdir().unwrap();
    let zones = [Whole, Logo, Wheel, Strip, Keys, Sides, Below, Stages];
    let of = |zone| {
        let mut lamp = lamp(&ALL, true);
        lamp.field = InputField::Light(zone);
        let light = Light {
            effect: STATIC,
            colour: Some(RED),
            speed: None,
        };
        (lamp, InputSetting::Light(zone, light))
    };
    let first: Vec<_> = (1..=40)
        .map(|id| device(id, zones.into_iter().map(of).collect()))
        .collect();
    let (mut all, mut kept) = (first.clone(), Kept::default());
    let well = |_: &InputSetting| Ok(WriteOutcome::Confirmed);
    for n in 1..=12 {
        let colour = Colour {
            r: 200 + n,
            g: 211,
            b: 199,
        };
        let mut run = start(Wish::Colour(colour), &all, kept);
        play(&mut run, &mut all, &well);
        assert_eq!(run.count(), (40, 40));
        kept = run.kept().clone();
    }
    let whole = kept.clone();
    kept.save(dir.path()).unwrap();
    assert_ne!(kept, whole, "fewer of our colours are remembered");
    let mut run = back(&load(&dir));
    let sent = play(&mut run, &mut all, &well);
    assert_eq!(sent.len(), 40 * zones.len());
    assert_eq!(all, first);
}

/// V10: something else was chosen, so what was still to come is not sent.
#[test]
fn a_run_that_is_cut_sends_nothing_more() {
    let mut all = vec![
        device(
            1,
            vec![
                (lamp(&ALL, true), shows(STATIC, Some(RED))),
                (dimmer(), dims(0)),
            ],
        ),
        lit(2, RED),
    ];
    // At every moment of the run.
    for at in 0..8 {
        let mut run = start(Wish::Colour(BLUE), &all, Kept::default());
        let (mut sent, mut cut) = (0_usize, None);
        for step in 0.. {
            if step == at {
                run.cut();
                cut = Some(sent);
            }
            let Some(next) = run.due(&all, now()) else {
                break;
            };
            match next {
                Do::Keep(edits) => run.was_kept(Ok(run.kept().clone().with(&edits))),
                Do::Read(id) => run.was_read(id, &Ok(()), &all),
                Do::Set(id, setting) => {
                    sent += 1;
                    // It is on its way when the person chooses.
                    if step + 1 == at {
                        run.cut();
                        cut = Some(sent);
                    }
                    let one = all.iter_mut().find(|d| d.peripheral.id == id).unwrap();
                    set(one, &setting);
                    run.answered(id, &Ok(WriteOutcome::Confirmed), &all, now());
                }
            }
        }
        assert!(run.done());
        assert_eq!(cut, Some(sent), "cut at {at}");
        if sent == 1 {
            assert_eq!(words(&run)[0], "Stopped. Has it: keys. Not: brightness");
        }
        all = vec![
            device(
                1,
                vec![
                    (lamp(&ALL, true), shows(STATIC, Some(RED))),
                    (dimmer(), dims(0)),
                ],
            ),
            lit(2, RED),
        ];
    }
}

/// V17: the lights of a device that cannot take the colour are named.
#[test]
fn lights_that_are_left_alone_are_named() {
    use crate::input_devices::LightZone::Logo;
    let mut logo = lamp(&ALL, true);
    logo.field = InputField::Light(Logo);
    logo.read_only = Some("why".to_owned());
    let off = Light {
        effect: LightEffect::Spectrum,
        colour: None,
        speed: None,
    };
    let own = vec![
        (lamp(&ALL, true), shows(STATIC, Some(RED))),
        (logo, InputSetting::Light(Logo, off)),
    ];
    let one = device(1, own);
    assert_eq!(
        said(&one, Wish::Colour(BLUE)),
        "Gets this colour: keys. Stays as it is: logo"
    );
    assert_eq!(said(&one, Wish::Off), "Goes off: keys. Stays on: logo");
}
