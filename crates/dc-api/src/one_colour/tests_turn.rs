//! What a device says of itself between its reading and each change, and which device it is. Each test is a fault that a
//! second review found on 2026-12-25. All devices are made up.

use std::collections::BTreeMap;

use dc_core::{DeviceId, ReadError, Reading};

use super::kept::Whose;
use super::tests::{
    ALL, RED, agreed, back, device, dimmer, dims, lamp, named, now, offer, on_disk, play, said,
    set, shows, start, words,
};
use super::*;
use crate::WriteOutcome;
use crate::input_devices::{
    Colour, InputField, InputSetting, InputSnapshot, LightEffect, LightZone, Limits,
};

const GREEN: Colour = Colour { r: 0, g: 255, b: 0 };
const BLUE: Colour = Colour { r: 0, g: 0, b: 255 };
const STATIC: LightEffect = LightEffect::Static;

fn still(colour: Colour) -> InputSetting {
    shows(STATIC, Some(colour))
}

fn lit(id: u8, colour: Colour) -> InputSnapshot {
    device(id, vec![(lamp(&ALL, true), still(colour))])
}

/// A mouse with stored profiles, which uses `profile`.
fn stored(profile: u8, colour: Colour) -> InputSnapshot {
    let choices = offer(InputField::Profile, Limits::Choices(vec![0, 1]), None);
    let all = vec![
        (choices, InputSetting::Profile(profile)),
        (lamp(&ALL, true), still(colour)),
    ];
    device(1, all)
}

/// It gave no answer when it was asked for its profile.
fn silent(mut device: InputSnapshot, has_offer: bool) -> InputSnapshot {
    let settings = device.settings.as_mut().unwrap();
    settings
        .values
        .insert(InputField::Profile, Reading::Error(ReadError::NoReply));
    if !has_offer {
        settings.values.remove(&InputField::Profile);
        settings.offers.retain(|o| o.field != InputField::Profile);
    }
    device
}

fn value(device: &InputSnapshot, field: InputField) -> InputSetting {
    let settings = device.settings.as_ref().unwrap();
    settings.values[&field].value().unwrap().shown().clone()
}

const KEYS: InputField = InputField::Light(LightZone::Keys);

/// M1, in both orders: the profile is not known for once.
#[test]
fn nothing_is_sent_while_the_profile_is_not_known() {
    let dir = tempfile::tempdir().unwrap();
    let load = || Kept::load(dir.path()).unwrap();
    let mut all = vec![stored(0, RED)];
    on_disk(
        &mut start(Wish::Colour(BLUE), &all, Kept::default()),
        &mut all,
        dir.path(),
    );
    for has_offer in [true, false] {
        let mut unknown = vec![silent(all[0].clone(), has_offer)];
        for wish in [Wish::Colour(GREEN), Wish::Off] {
            let mut run = start(wish, &unknown, load());
            assert_eq!(on_disk(&mut run, &mut unknown, dir.path()), []);
            assert!(
                words(&run)[0].contains("which stored profile"),
                "{:?}",
                words(&run)
            );
        }
        let mut run = back(&load());
        assert_eq!(on_disk(&mut run, &mut unknown, dir.path()), []);
        assert!(
            words(&run)[0].contains("which stored profile"),
            "{:?}",
            words(&run)
        );
    }
    let mut run = back(&load());
    assert_eq!(on_disk(&mut run, &mut all, dir.path()), [still(RED)]);

    // Not known the first time, and it does not even say that it has profiles.
    let mut all = vec![silent(stored(0, RED), false)];
    on_disk(
        &mut start(Wish::Colour(BLUE), &all, load()),
        &mut all,
        dir.path(),
    );
    let mut known = vec![stored(0, BLUE)];
    let mut run = start(Wish::Colour(GREEN), &known, load());
    assert_eq!(on_disk(&mut run, &mut known, dir.path()), []);
    assert!(
        words(&run)[0].contains("What it had before"),
        "{:?}",
        words(&run)
    );
}

/// M2: by its receiver and then by its cable, which has another product number and writes the name a little differently.
#[test]
fn one_mouse_by_two_connections() {
    // Under another id, and under the same one.
    for id in [9, 1] {
        two_connections(id);
    }
}

fn two_connections(id: u8) {
    let dir = tempfile::tempdir().unwrap();
    let load = || Kept::load(dir.path()).unwrap();
    let mut all = vec![lit(1, RED)];
    all[0].peripheral.name = Some("Razer Mouse".to_owned());
    on_disk(
        &mut start(Wish::Colour(BLUE), &all, Kept::default()),
        &mut all,
        dir.path(),
    );
    let mut cable = all.clone();
    cable[0].peripheral.id = DeviceId::from_bytes([id; 16]);
    cable[0].peripheral.name = Some("Razer Razer Mouse".to_owned());
    cable[0].ids.1 ^= 1;
    let green = Wish::Colour(GREEN);
    let mut run = start(green, &cable, load());
    assert_eq!(on_disk(&mut run, &mut cable, dir.path()), []);
    assert!(
        words(&run)[0].contains("another connection"),
        "{:?}",
        words(&run)
    );

    // What is kept is offered, and nothing is taken for certain. Also after a colour that the person said yes to.
    for colour in [BLUE, GREEN] {
        if colour == GREEN {
            let yes = agreed(green, &cable, &load());
            let mut run = Run::new(green, &named(&cable), &yes, load());
            assert_eq!(on_disk(&mut run, &mut cable, dir.path()), [still(GREEN)]);
        }
        let twins = may_be_same(&cable, &load());
        assert_eq!(twins.len(), 1, "{colour:?}");
        assert!(
            twins[0].text.starts_with("May be the same device"),
            "{}",
            twins[0].text
        );
        assert!(
            twins[0].text.contains("One colour, #FF0000"),
            "{}",
            twins[0].text
        );
        let mut run = back(&load());
        let mut both = cable.clone();
        assert_eq!(on_disk(&mut run, &mut both, dir.path()), []);
    }
    // While the first one is there and on, it is another device.
    if id != 1 {
        let both = [all[0].clone(), cable[0].clone()];
        assert_eq!(may_be_same(&both, &load()).len(), 0);
    }

    // The person says that it is the same.
    let twins = may_be_same(&cable, &load());
    let same = [twins[0].edit.clone()];
    let kept = load().with(&same);
    let mut run = back(&kept).after(same.to_vec());
    assert_eq!(on_disk(&mut run, &mut cable, dir.path()), [still(RED)]);
    assert_eq!(run.count(), (1, 1), "{:?}", words(&run));
    assert!(load().is_empty());
}

/// Two lights, sent one after the other. `at`: before which change something else happens; 2 is after the last.
fn between(
    run: &mut Run,
    devices: &mut [InputSnapshot],
    at: usize,
    happens: &dyn Fn(&mut InputSnapshot),
) -> Vec<InputSetting> {
    let (mut sent, mut kept, mut done) = (Vec::new(), run.kept().clone(), false);
    while let Some(next) = run.due(devices, now()) {
        match next {
            Do::Read(id) => run.was_read(id, &Ok(()), devices),
            Do::Keep(edits) => {
                kept = kept.with(&edits);
                run.was_kept(Ok(kept.clone()));
            }
            Do::Tell(..) => panic!("each of these says what it has"),
            Do::Set(id, setting) => {
                set(&mut devices[0], &setting);
                sent.push(setting);
                run.answered(id, &Ok(WriteOutcome::Confirmed), devices, now());
            }
        }
        if !done
            && sent.len() == at
            && (at != 0
                || run
                    .turn()
                    .is_some_and(|_| !run.lines()[0].targets.is_empty()))
        {
            happens(&mut devices[0]);
            done = true;
        }
    }
    assert!(done && run.done());
    sent
}

/// M3: the device says that a light, or its profile, is another one now.
#[test]
fn each_change_is_only_for_what_the_device_still_says() {
    let first = || {
        vec![device(
            1,
            vec![(lamp(&ALL, true), still(RED)), (dimmer(), dims(0))],
        )]
    };
    let foreign = |d: &mut InputSnapshot| set(d, &dims(75));
    let mut all = first();
    let mut run = start(Wish::Colour(BLUE), &all, Kept::default());
    assert_eq!(between(&mut run, &mut all, 1, &foreign), [still(BLUE)]);
    assert_eq!(run.count(), (0, 1));
    assert_eq!(
        words(&run),
        ["Was changed after it was read, so that was left as it is. Has it: keys. Not: brightness"]
    );
    assert_eq!(
        value(&all[0], InputField::Brightness(LightZone::Keys)),
        dims(75)
    );
    // What was not sent is not kept.
    assert_eq!(
        play(&mut back(run.kept()), &mut all, &|_| Ok(
            WriteOutcome::Confirmed
        )),
        [still(RED)]
    );

    // The same while it is put back.
    let mut all = first();
    let mut run = start(Wish::Colour(BLUE), &all, Kept::default());
    play(&mut run, &mut all, &|_| Ok(WriteOutcome::Confirmed));
    let mut run = back(run.kept());
    assert_eq!(between(&mut run, &mut all, 1, &foreign), [still(RED)]);
    assert_eq!(run.count(), (0, 1));

    // A light that was confirmed and is another one at the end does not count as confirmed.
    let mut all = first();
    let mut run = start(Wish::Colour(BLUE), &all, Kept::default());
    let other = |d: &mut InputSnapshot| set(d, &still(GREEN));
    assert_eq!(between(&mut run, &mut all, 1, &other).len(), 2);
    assert_eq!(run.count(), (0, 1), "{:?}", words(&run));
    assert!(
        words(&run)[0].ends_with("Has it: brightness. Not: keys"),
        "{:?}",
        words(&run)
    );

    // Another profile: nothing more goes to it.
    let mut two = stored(0, RED);
    let extra = first().remove(0).settings.unwrap();
    let settings = two.settings.as_mut().unwrap();
    settings.offers.push(extra.offers[1].clone());
    settings.values.insert(
        InputField::Brightness(LightZone::Keys),
        extra.values[&InputField::Brightness(LightZone::Keys)].clone(),
    );
    let mut all = vec![two];
    let mut run = start(Wish::Colour(BLUE), &all, Kept::default());
    let profile = |d: &mut InputSnapshot| set(d, &InputSetting::Profile(1));
    assert_eq!(between(&mut run, &mut all, 1, &profile), [still(BLUE)]);
    assert_eq!(run.count(), (0, 1));
}

/// Why a change that is noted already does not go out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// The light was changed after it was read.
    Changed,
    /// The person stopped it.
    Stopped,
}

/// What was noted and never sent is not in the file afterwards, and what was in it before that run still is.
#[test]
fn the_file_has_no_light_that_was_noted_and_not_sent() {
    let bright = InputField::Brightness(LightZone::Keys);
    // The first change is the light, the second its brightness.
    let changes = [KEYS, bright];
    for (nth, held, had) in [
        (0, Held::Changed, false),
        (0, Held::Changed, true),
        (0, Held::Stopped, false),
        (0, Held::Stopped, true),
        (1, Held::Changed, false),
        (1, Held::Changed, true),
        (1, Held::Stopped, false),
        (1, Held::Stopped, true),
    ] {
        let what = format!("change {nth}, {held:?}, in the file before: {had}");
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::new(dir.path().to_owned());
        let lights = vec![(lamp(&ALL, true), still(RED)), (dimmer(), dims(0))];
        let mut all = vec![device(1, lights)];
        let whose = Whose::of(&all[0]);
        if had {
            let mut first = start(Wish::Colour(BLUE), &all, Kept::default());
            on_disk(&mut first, &mut all, dir.path());
            set(&mut all[0], &dims(0));
        }
        let before = store.load().unwrap();
        assert_eq!(
            before.fields(&whose).len(),
            if had { 2 } else { 0 },
            "{what}"
        );

        let mut run = start(Wish::Colour(GREEN), &all, before);
        let (mut sent, mut noted) = (Vec::new(), 0);
        while let Some(next) = run.due(&all, now()) {
            match next {
                Do::Read(id) => run.was_read(id, &Ok(()), &all),
                Do::Tell(..) => panic!("each of these says what it has"),
                Do::Set(id, setting) => {
                    set(&mut all[0], &setting);
                    sent.push(setting.field());
                    run.answered(id, &Ok(WriteOutcome::Confirmed), &all, now());
                }
                Do::Keep(edits) => {
                    run.was_kept(store.edit(&edits));
                    if run.lines()[0].noted.is_none() {
                        continue;
                    }
                    let in_file = store.load().unwrap().fields(&whose);
                    assert!(in_file.contains(&changes[noted]), "{what}: noted first");
                    if noted == nth {
                        match held {
                            Held::Stopped => run.cut(),
                            Held::Changed if nth == 0 => {
                                set(&mut all[0], &shows(LightEffect::Spectrum, None));
                            }
                            Held::Changed => set(&mut all[0], &dims(75)),
                        }
                    }
                    noted += 1;
                }
            }
        }
        assert!(run.done(), "{what}");
        assert_eq!(noted, nth + 1, "{what}");
        assert_eq!(sent, changes[..nth], "{what}");

        let after = store.load().unwrap();
        let there = if had { &changes[..] } else { &changes[..nth] };
        assert_eq!(after.fields(&whose), there, "{what}");
        assert_eq!(run.kept().fields(&whose), there, "{what}");
        // And it is still what it had first.
        for (light, first) in after.lights(&whose).iter().zip([still(RED), dims(0)]) {
            assert!(light.before.is(&first), "{what}: {light:?}");
        }
    }
}

/// S1: what it had first is gone, and that is said again at the next colour. It asks for no new yes.
#[test]
fn a_second_colour_says_that_nothing_can_be_put_back() {
    let wave = shows(LightEffect::Wave, None);
    let mut all = vec![device(1, vec![(lamp(&ALL, true), wave)])];
    let blue = Wish::Colour(BLUE);
    let yes = agreed(blue, &all, &Kept::default());
    let mut run = Run::new(blue, &named(&all), &yes, Kept::default());
    play(&mut run, &mut all, &|_| Ok(WriteOutcome::Confirmed));
    let Plan::Does(deed) = plan(&all[0], Wish::Colour(GREEN), run.kept()) else {
        panic!("it can be changed");
    };
    assert!(deed.loses.is_empty());
    assert!(deed.no_way_back.unwrap().contains("could not be kept"));
    assert_eq!(
        said(&all[0], blue),
        "Has this colour already. Nothing is sent"
    );
}

/// S2: the yes of the first try was for what was there then.
#[test]
fn trying_again_does_not_undo_a_change_that_came_since() {
    let mut all = vec![lit(1, RED)];
    let mut run = start(Wish::Colour(BLUE), &all, Kept::default());
    play(&mut run, &mut all, &|_| Ok(WriteOutcome::Confirmed));
    set(&mut all[0], &still(GREEN));
    let kept = run.kept().clone();
    let seen = BTreeMap::from([(all[0].peripheral.id, changes_elsewhere(&all[0], &kept))]);
    let mut run = Run::back(kept, &named(&all), &seen);
    play(&mut run, &mut all, &|_| Ok(WriteOutcome::NotConfirmed));
    // Somebody chose green again meanwhile.
    run.again(&all);
    assert_eq!(
        play(&mut run, &mut all, &|_| Ok(WriteOutcome::Confirmed)),
        []
    );
    assert_eq!(value(&all[0], KEYS), still(GREEN));
}

/// S4: what a program left that was ended while it wrote.
#[test]
fn half_written_files_go_and_no_others() {
    let dir = tempfile::tempdir().unwrap();
    let make = |name: &str| std::fs::write(dir.path().join(name), "").unwrap();
    let ours = ["lights-before.json.12.0.tmp", "lights-before.json.7.33.tmp"];
    let theirs = [
        "lights-before.json.tmp",
        "lights-before.json.a.0.tmp",
        "scenes.json.12.0.tmp",
        "lights-before.json.1.2.tmp.bak",
    ];
    ours.iter().chain(&theirs).for_each(|n| make(n));
    let mut other = Store::new(dir.path().to_owned());
    // Not while another program has the lock.
    other.edit(&[]).unwrap();
    make(ours[0]);
    assert_eq!(
        Store::new(dir.path().to_owned()).edit(&[]),
        Err(KeptError::Busy)
    );
    assert!(dir.path().join(ours[0]).exists());
    other.end();
    Store::new(dir.path().to_owned()).edit(&[]).unwrap();
    assert!(ours.iter().all(|n| !dir.path().join(n).exists()));
    assert!(theirs.iter().all(|n| dir.path().join(n).exists()));
}

/// Both ids have something of one light: the person's answer moves what can move, and drops nothing.
#[test]
fn saying_that_it_is_the_same_loses_nothing() {
    let two = |id, colour, percent| {
        let all = vec![(lamp(&ALL, true), still(colour)), (dimmer(), dims(percent))];
        let mut one = device(id, all);
        one.peripheral.name = Some("Board".to_owned());
        one
    };
    let well = |_: &InputSetting| Ok(WriteOutcome::Confirmed);
    let mut first = vec![two(1, RED, 0)];
    let mut run = start(Wish::Colour(BLUE), &first, Kept::default());
    play(&mut run, &mut first, &well);
    // At the other port its colour is ours, and its brightness is what the person chose there.
    let mut second = vec![two(2, BLUE, 0)];
    let green = Wish::Colour(GREEN);
    let yes = agreed(green, &second, run.kept());
    let mut run = Run::new(green, &named(&second), &yes, run.kept().clone());
    play(&mut run, &mut second, &well);
    let kept = run.kept().clone();
    let twins = may_be_same(&second, &kept);
    let kept = kept.with(&[twins[0].edit.clone()]);
    let mut run = back(&kept);
    let sent = play(&mut run, &mut second, &well);
    assert_eq!(sent[0], still(RED));
    assert_eq!(run.kept().devices().len(), 1, "{:?}", run.kept());
}

/// It fell asleep right after it was read, and woke with a colour of something else.
#[test]
fn a_put_back_is_not_worked_out_from_old_values() {
    let mut all = vec![lit(1, RED)];
    let mut run = start(Wish::Colour(BLUE), &all, Kept::default());
    play(&mut run, &mut all, &|_| Ok(WriteOutcome::Confirmed));
    set(&mut all[0], &still(GREEN));
    let settings = all[0].settings.as_mut().unwrap();
    let old = settings.values[&KEYS].clone().make_stale(now());
    settings.values.insert(KEYS, old);
    let mut run = back(run.kept());
    assert_eq!(
        play(&mut run, &mut all, &|_| Ok(WriteOutcome::Confirmed)),
        []
    );
    assert_eq!(run.count(), (0, 1));
}

/// Another program sends at the moment when the person's answer is to be written: nothing goes on without it.
#[test]
fn which_device_it_is_is_not_forgotten_when_another_program_is_busy() {
    let dir = tempfile::tempdir().unwrap();
    let mut all = vec![lit(1, RED)];
    let mut run = start(Wish::Colour(BLUE), &all, Kept::default());
    on_disk(&mut run, &mut all, dir.path());
    all[0].peripheral.id = DeviceId::from_bytes([9; 16]);
    let kept = Kept::load(dir.path()).unwrap();
    let edit = may_be_same(&all, &kept)[0].edit.clone();
    let mut run = back(&kept.with(std::slice::from_ref(&edit))).after(vec![edit]);
    let mut other = Store::new(dir.path().to_owned());
    other.edit(&[]).unwrap();
    let Some(Do::Keep(edits)) = run.due(&all, now()) else {
        panic!("it is written first");
    };
    run.was_kept(Store::new(dir.path().to_owned()).edit(&edits));
    // It is done just now, and that changes nothing for this run.
    other.end();
    assert_eq!(on_disk(&mut run, &mut all, dir.path()), []);
    assert!(
        words(&run)[0].contains("at this moment"),
        "{:?}",
        words(&run)
    );
    run.again(&all);
    assert_eq!(on_disk(&mut run, &mut all, dir.path()), [still(RED)]);
}
