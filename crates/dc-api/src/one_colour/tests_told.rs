//! A keyboard that never says which colours it has (design/mock/one-colour.js, `one-mute*`): it is told, counts as sent and not as
//! confirmed, and goes back to its own lights.

use super::tests::*;
use super::*;
use crate::ApiError;
use crate::input_devices::{InputSnapshot, InputState, Lights, ToldLights};

fn apex() -> InputSnapshot {
    let mut apex = device(9, Vec::new());
    apex.settings = None;
    apex.told_lights = ToldLights::Can { own_tried: true };
    apex
}

fn basilisk() -> InputSnapshot {
    use crate::input_devices::LightEffect;
    device(
        1,
        vec![(lamp(&ALL, true), shows(LightEffect::Spectrum, None))],
    )
}

/// Plays a run whose keyboard is told all right, or is not. What it was told.
fn play_told(
    run: &mut Run,
    devices: &mut [InputSnapshot],
    end: &Result<dc_core::Timestamp, ApiError>,
) -> Vec<Lights> {
    let mut told = Vec::new();
    while let Some(next) = run.due(devices, now()) {
        assert_eq!(run.asked(), Some(next.clone()), "it is asked for once");
        match next {
            // Its page has no settings.
            Do::Read(id) => {
                let reason = "none";
                run.was_read(id, &Err(ApiError::NotSupported { reason }), devices);
            }
            Do::Keep(edits) => run.was_kept(Ok(run.kept().clone().with(&edits))),
            Do::Set(..) => panic!("nothing of it can be set"),
            Do::Tell(id, lights) => {
                assert!(!run.kept().is_empty(), "its own lights are noted first");
                told.push(lights);
                run.was_told(id, end, devices);
            }
        }
    }
    assert!(run.done());
    told
}

#[test]
fn it_is_told_and_never_counts_as_confirmed() {
    let mut devices = vec![apex()];
    let wish = Wish::Colour(RED);
    assert!(has_light(&devices[0]));
    let Plan::Tells(deed) = plan(&devices[0], wish, &Kept::default()) else {
        panic!("it is told");
    };
    assert_eq!(
        deed.line,
        "Gets this colour: all keys, until it is unplugged. It can't say whether it has it"
    );
    assert_eq!((deed.shows, deed.no_way_back), (Shows::Colour(RED), None));

    let mut run = start(wish, &devices, Kept::default());
    let told = play_told(&mut run, &mut devices, &Ok(now()));
    assert_eq!(told, [Lights::One(RED)]);
    assert_eq!(run.count(), (0, 1), "nobody can confirm it");
    assert_eq!(run.lines()[0].state, State::Ended(End::Sent(now())));
    assert_eq!(
        run.failed(&devices),
        (vec![], vec![]),
        "it is not tried again"
    );
    let time = |_| "at 14:32".to_owned();
    assert_eq!(
        run.lines()[0].outcome_at(run.goal(), time).unwrap(),
        "Sent at 14:32. It does not say whether it took it"
    );

    // A second one does not take the first for what it had.
    let mut run = start(Wish::Off, &devices, run.kept().clone());
    let told = play_told(&mut run, &mut devices, &Ok(now()));
    let dark = crate::input_devices::Colour { r: 0, g: 0, b: 0 };
    assert_eq!(told, [Lights::One(dark)]);
    let kept = run.kept().clone();
    assert_eq!(
        what_is_kept(&kept, devices[0].peripheral.id),
        "Its own lights"
    );
    assert!(changed_elsewhere(&devices[0], &kept).is_none());

    let mut run = back(&kept);
    let told = play_told(&mut run, &mut devices, &Ok(now()));
    assert_eq!(told, [Lights::Own]);
    assert!(run.kept().is_empty(), "nothing will ever say more");
    assert_eq!(
        run.lines()[0].outcome_at(run.goal(), time).unwrap(),
        "Its own lights again. Sent at 14:32"
    );
}

#[test]
fn what_is_kept_of_it_lasts_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let devices = vec![apex(), basilisk()];
    let mut run = start(Wish::Colour(RED), &devices, Kept::default());
    let sent = on_disk(&mut run, &mut devices.clone(), dir.path());
    assert_eq!(sent.len(), 1, "the other one is set as always");
    assert_eq!(run.count(), (1, 2));
    let kept = Kept::load(dir.path()).unwrap();
    assert_eq!(&kept, run.kept());
    assert!(matches!(plan_back(&devices[0], &kept), Plan::Tells(_)));
}

#[test]
fn one_that_could_not_be_told_keeps_its_way_back() {
    let mut devices = vec![apex()];
    let mut run = start(Wish::Colour(RED), &devices, Kept::default());
    let refused = ApiError::Refused {
        reason: "it broke off",
    };
    play_told(&mut run, &mut devices, &Err(refused));
    let ended = &run.lines()[0].state;
    assert!(matches!(ended, State::Ended(End::Refused(_))), "{ended:?}");
    assert_eq!(run.failed(&devices).0.len(), 1);
    assert!(!run.kept().is_empty());
}

#[test]
fn unplugged_it_has_its_own_lights_again_and_nothing_is_kept() {
    let mut devices = vec![apex()];
    let mut run = start(Wish::Colour(RED), &devices, Kept::default());
    play_told(&mut run, &mut devices, &Ok(now()));
    let kept = run.kept().clone();
    let id = devices[0].peripheral.id;
    assert!(own_by_itself(&kept, id).is_some());
    devices[0].state = InputState::Unplugged;
    let mut run = back(&kept);
    assert_eq!(play_told(&mut run, &mut devices, &Ok(now())), []);
    assert!(run.kept().is_empty());
    assert!(words(&run)[0].starts_with("Is not plugged in. Without power"));
}

#[test]
fn another_firmware_or_one_not_looked_at_gets_nothing() {
    let mut one = apex();
    let of = |one: &InputSnapshot| plan(one, Wish::Off, &Kept::default());
    one.told_lights = ToldLights::NotLooked;
    assert_eq!(of(&one), Plan::NotRead);
    assert!(has_light(&one));
    one.told_lights = ToldLights::Cannot("only the firmware 4.16.8 is known");
    let why = "Only the firmware 4.16.8 is known".to_owned();
    assert_eq!(of(&one), Plan::LeftOut(why));
    assert!(!has_light(&one));
    one.told_lights = ToldLights::Can { own_tried: false };
    let Plan::Tells(deed) = of(&one) else {
        panic!("it is told");
    };
    assert!(
        deed.line
            .contains("nobody has tried to put its own lights back")
    );
}
