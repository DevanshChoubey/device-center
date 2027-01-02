//! Advanced keys, including the documented four-step actions.

use super::*;

#[test]
fn a_pair_is_the_captured_message_and_is_stored_by_a_report_of_its_own() {
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    let pair = |with: u8| JobChange::Use(KeyJob::LastWins { with: with.into() });
    let reading = confirmed(keyboard.job(&mut backup, A, pair(D)));
    assert_eq!(keyboard.profile.jobs, PAIR);
    assert_eq!(
        keyboard.changes(),
        [(true, 0x18), (false, 0x35), (false, 0x26)]
    );
    assert_eq!(changed_jobs(&backup, &reading).unwrap().len(), 2);
    assert!(
        is_refused(&keyboard.job(&mut backup, S, pair(D))),
        "D has one"
    );
    // The Fn key types nothing.
    assert!(is_refused(&keyboard.job(&mut backup, S, pair(FN))));
    confirmed(keyboard.job(&mut backup, D, JobChange::Off));
    assert_eq!(keyboard.read().raw_depths, backup.depths());
    let mut refused = |to| {
        let model = keyboard.model();
        change_job(model, &mut backup, A.into(), JobChange::Use(to), later()).err()
    };
    let not = Some(NotChanged::NotPossible);
    assert_eq!(refused(KeyJob::Stays { repeats: true }), not);
    let tap = KeyStroke::new(0, 4).unwrap();
    assert_eq!(refused(KeyJob::TapHold { tap, within: 200 }), not);
    assert!(refused(KeyJob::LastWins { with: A.into() }).is_some());
}

// derived-upstream: `OpenMouse-Project/keyboard-protocol` dc94eed9, `docs/wooting-support.md` L358-L376 (Wootility 5.4.2): 1 neither, 2 the key that has
// the job, 3 the other. "Rappy Snappy" is observed: `eng1n88r/wooting` 7d4c6ad0, `docs/captures/README.md` L122.
#[test]
fn every_way_of_a_pair_is_the_message_of_the_makers_app() {
    let pair = |mode: u8| {
        vec![
            0x0A, 0x0C, 0x2A, 0x06, 0x08, 0x63, 0x10, mode, 0x18, 0x00, 0x40, 0x61, 0x48, 0x00,
            0x10, 0x00, 0x18, 0x01,
        ]
    };
    let rappy = vec![
        0x0A, 0x0A, 0x22, 0x04, 0x08, 0x63, 0x10, 0x00, 0x40, 0x61, 0x48, 0x00, 0x10, 0x00, 0x18,
        0x01,
    ];
    let mut keyboard = Keyboard::new();
    let mut backup = back_up(&keyboard.read()).unwrap();
    for (from, with, counts, message) in [
        (A, D, Counts::This, pair(2)),
        // The same two keys in another way, without taking it off first, and from the other key.
        (A, D, Counts::Other, pair(3)),
        (D, A, Counts::Other, pair(2)),
        (D, A, Counts::This, pair(3)),
        (D, A, Counts::Deeper, rappy),
        (A, D, Counts::Neither, pair(1)),
    ] {
        let one_of = |with: u8, counts| KeyJob::OneOf {
            with: with.into(),
            counts,
        };
        let job = one_of(with, counts);
        let reading = confirmed(keyboard.job(&mut backup, from, JobChange::Use(job)));
        assert_eq!(keyboard.profile.jobs, message, "{counts:?}");
        assert_eq!(depth(&reading, from).job, Some(job));
        let turned = one_of(from, counts.turned());
        assert_eq!(depth(&reading, with).job, Some(turned));
        assert_eq!(changed_jobs(&backup, &reading).unwrap().len(), 2);
    }
    let with = W.into();
    let counts = Counts::This;
    let third = JobChange::Use(KeyJob::OneOf { with, counts });
    assert!(is_refused(&keyboard.job(&mut backup, A, third)));
    confirmed(keyboard.job(&mut backup, D, JobChange::Off));
    assert_eq!(keyboard.read().raw_depths, backup.depths());
}

// observed: `docs/captures/README.md` L122 there, what Wootility 5.4.2 wrote for "Rappy Snappy" of A and D. "Both" is the number 0 too, but of a pair in
// another field, which is not of ours.
#[test]
fn the_deeper_one_and_both_are_never_taken_for_each_other() {
    let rappy = [
        0x0A, 0x0A, 0x22, 0x04, 0x08, 0x63, 0x10, 0x00, 0x40, 0x61, 0x48, 0x00, 0x10, 0x00, 0x18,
        0x01,
    ];
    let both = [
        0x0A, 0x0C, 0x2A, 0x06, 0x08, 0x63, 0x10, 0x00, 0x18, 0x00, 0x40, 0x61, 0x48, 0x00, 0x10,
        0x00, 0x18, 0x01,
    ];
    let deeper = |with: u8| KeyJob::OneOf {
        with: with.into(),
        counts: Counts::Deeper,
    };
    let reading = Keyboard::with(&[], &rappy).read();
    assert_eq!(depth(&reading, A).job, Some(deeper(D)));
    assert_eq!(depth(&reading, D).job, Some(deeper(A)));
    let mut keyboard = Keyboard::with(&[], &both);
    let reading = keyboard.read();
    for key in [A, D] {
        assert_eq!(depth(&reading, key).job, Some(KeyJob::Other));
    }
    // Neither is it written over, nor confirmed as the other.
    let mut backup = back_up(&reading).unwrap();
    let change = JobChange::Use(deeper(D));
    assert!(is_refused(&keyboard.job(&mut backup, A, change)));
    assert_eq!(keyboard.profile.jobs, both);
}

// observed: 60HE+, firmware 2.13.0: "Toggle Key" of the Menu key, with its own code (`docs/wooting-support.md` there, L145).
#[test]
fn a_key_that_stays_holds_itself() {
    let mut keyboard = Keyboard::with(&[], &PAIR);
    let mut backup = back_up(&keyboard.read()).unwrap();
    let stays = KeyJob::Stays { repeats: false };
    let reading = confirmed(keyboard.job(&mut backup, S, JobChange::Use(stays)));
    assert_eq!(depth(&reading, S).job, Some(stays));
    let code = codes_of()[usize::from(S)];
    let toggle = [
        0x0A, 0x08, 0x1A, 0x02, 0x08, code, 0x40, 0x62, 0x48, 0x00, 0x10, 0x00, 0x18, 0x02,
    ];
    assert_eq!(keyboard.profile.jobs, [&PAIR[..14], &toggle].concat());
    confirmed(keyboard.job(&mut backup, S, JobChange::Off));
    assert_eq!(keyboard.profile.jobs, PAIR);
}

/// observed: 60HE+, firmware 2.14.1 (`docs/captures/README.md` L124-L127): W, and the left Shift when it is fully pressed.
const RUN: [u8; 24] = [
    0x0A, 0x12, 0x0A, 0x0C, 0x0A, 0x04, 0x17, 0x64, 0xFF, 0xFF, 0x12, 0x04, 0xA9, 0xA4, 0xA8, 0xAA,
    0x40, 0x42, 0x48, 0x00, 0x10, 0x00, 0x18, 0x01,
];

/// The same in words.
fn run() -> ByDepth {
    let key = |modifiers, usage| KeyStroke::new(modifiers, usage).unwrap();
    let walk = DepthKey {
        key: key(0, 0x1A),
        does: [Press, Nothing, Nothing, LetGo],
    };
    let run = DepthKey {
        key: key(2, 0),
        does: [LetGo, Press, LetGo, LetGo],
    };
    ByDepth {
        points: None,
        keys: [Some(walk), Some(run), None, None],
    }
}

/// The jobs of a profile as they would be with this one for W.
fn with_deep(jobs: &[u8], job: ByDepth) -> Option<Values> {
    let kind = Kind::wanted(KeyJob::ByDepth(job), 23)?;
    let profile = Values {
        slot: 0,
        base: BASE.to_vec(),
        depths: Vec::new(),
        rapids: Vec::new(),
        jobs: jobs.to_vec(),
    };
    profile.with_job(W, None, kind)
}

#[test]
fn a_key_that_does_several_things_by_depth_would_be_the_captured_message() {
    let values = with_deep(&[], run()).unwrap();
    assert_eq!(values.jobs, RUN);
    assert_eq!(values.deep(W).and_then(Dks::job), Some(run()));
    // It goes beside a pair, which stays byte for byte.
    let both = with_deep(&PAIR, run()).unwrap();
    assert_eq!(both.jobs[..14], PAIR[..14]);
    assert_eq!(both.jobs[14..34], RUN[..20]);
    let can = crate::input::wooting::deep::CAN;
    assert!(can.points.is_none() && can.fits(None) && !can.by_state);
}

#[test]
fn what_could_stay_pressed_or_has_a_second_depth_is_never_built() {
    let mut stays = run();
    stays.keys[0] = stays.keys[0].map(|k| DepthKey {
        does: [Press, Nothing, LetGo, Nothing],
        ..k
    });
    assert_eq!(with_deep(&[], stays), None);
    let points = Some(DepthPoints {
        first: PressDepth(80),
        second: PressDepth(300),
    });
    assert_eq!(with_deep(&[], ByDepth { points, ..run() }), None);
    let mut second = RUN.to_vec();
    second.splice(16..16, [0x18, 0x05]);
    (second[1], second[3]) = (0x14, 0x0E);
    let mut strange = RUN.to_vec();
    strange[7] = 0xEA;
    for jobs in [second, strange] {
        let values = Values {
            jobs,
            ..with_deep(&[], run()).unwrap()
        };
        assert_eq!(values.deep(W).and_then(Dks::job), None);
    }
}

// Every other model remains closed, including the 60HE and the 60HE v2.
#[test]
fn it_is_closed_so_nothing_of_it_is_offered_changed_or_taken_off() {
    for model in MODELS.iter().filter(|m| m.name != "60HE+") {
        let mut keyboard = Keyboard::with(&[], &RUN);
        keyboard.product = model.product;
        let reading = keyboard.read();
        assert_eq!(reading.jobs.by_depth, None);
        assert_eq!(depth(&reading, W).job, Some(KeyJob::Other));
        let mut backup = back_up(&reading).unwrap();
        for key in [W, S] {
            let change = JobChange::Use(KeyJob::ByDepth(run()));
            let why = change_job(keyboard.model(), &mut backup, key.into(), change, later());
            assert_eq!(why.err(), Some(NotChanged::NotPossible));
        }
        assert!(is_refused(&keyboard.job(&mut backup, W, JobChange::Off)));
        assert_eq!(keyboard.changes(), []);
        assert_eq!(keyboard.profile.jobs, RUN);
    }
}

#[test]
fn only_wired_plus_with_a_documented_version_offers_four_steps() {
    // derived-upstream: `OpenMouse` 518e27c7 docs/wooting-support.md and
    // eng1n88r 7d4c6ad0 docs/captures/README.md, sessions 2 and 3.
    for product in 0x1320..=0x1322 {
        for version in [[2, 13, 0], [2, 14, 1], [2, 14, 2]] {
            let mut keyboard = Keyboard::with(&[], &RUN);
            keyboard.product = product;
            keyboard.version = version;
            let reading = keyboard.read();
            assert_eq!(
                reading.jobs.by_depth,
                Some(crate::input::wooting::deep::CAN)
            );
            assert_eq!(depth(&reading, W).job, Some(KeyJob::ByDepth(run())));
            assert!(reading.jobs.not_tried);
        }
    }
}

#[test]
fn partial_lists_are_never_taken_for_whole_ones() {
    // derived-upstream: `OpenMouse` 518e27c7 docs/wooting-support.md L378–390,
    // startPoint must be zero and totalItems must count all the entries.
    for trailer in [
        vec![16, 1, 24, 1],
        vec![16, 0, 24, 2],
        vec![16, 0],
        vec![16, 0, 24, 1, 24, 1],
    ] {
        let jobs = [&PAIR[..14], &trailer].concat();
        let mut keyboard = Keyboard::with(&[], &jobs);
        let dialog = read(keyboard.model(), 0, (VENDOR, PLUS)).unwrap();
        assert_eq!(
            keyboard.talk(dialog),
            KeyOutcome::NotRead(ReadError::NotReported)
        );
        assert!(Ask::of(&Ask::SetJobs(jobs).report().unwrap(), true).is_none());
    }
}

#[test]
fn another_way_than_asked_for_is_not_confirmed() {
    let mut keyboard = Keyboard::with(&[], &PAIR);
    let mut backup = back_up(&keyboard.read()).unwrap();
    keyboard.deaf = true;
    let with = D.into();
    let counts = Counts::Neither;
    let change = JobChange::Use(KeyJob::OneOf { with, counts });
    let outcome = keyboard.job(&mut backup, A, change);
    assert!(
        matches!(&outcome, KeyOutcome::Differs(_, places) if *places == [A.into(), D.into()]),
        "{outcome:?}"
    );
}

#[test]
fn a_job_that_is_not_ours_is_shown_as_another_and_stays() {
    // observed: 60HE+, firmware 2.14.1: a toggle of a layer key; a pair of which both count, and one that does so all the way down. The number in
    // the third was seen as 0 only.
    for jobs in [
        &[
            0x0A, 0x09, 0x1A, 0x03, 0x08, 0xEA, 0x01, 0x40, 0x61, 0x48, 0x00, 0x10, 0x00, 0x18,
            0x01,
        ][..],
        &[
            0x0A, 0x0A, 0x22, 0x04, 0x08, 0x63, 0x10, 0x01, 0x40, 0x61, 0x48, 0x00, 0x10, 0x00,
            0x18, 0x01,
        ],
        &[
            0x0A, 0x0C, 0x2A, 0x06, 0x08, 0x63, 0x10, 0x00, 0x18, 0x00, 0x40, 0x61, 0x48, 0x00,
            0x10, 0x00, 0x18, 0x01,
        ],
        &[
            0x0A, 0x0C, 0x2A, 0x06, 0x08, 0x63, 0x10, 0x04, 0x18, 0x01, 0x40, 0x61, 0x48, 0x00,
            0x10, 0x00, 0x18, 0x01,
        ],
    ] {
        let mut keyboard = Keyboard::with(&[], jobs);
        let reading = keyboard.read();
        assert_eq!(depth(&reading, A).job, Some(KeyJob::Other), "{jobs:02X?}");
        let mut backup = back_up(&reading).unwrap();
        assert!(is_refused(&keyboard.job(&mut backup, A, JobChange::Off)));
        let new = JobChange::Use(KeyJob::LastWins { with: W.into() });
        assert!(is_refused(&keyboard.job(&mut backup, A, new)));
        // Another pair goes beside it.
        confirmed(keyboard.job(&mut backup, S, new));
        assert!(keyboard.profile.jobs.starts_with(&jobs[..jobs.len() - 4]));
        assert!(keyboard.profile.jobs.ends_with(&[0x10, 0x00, 0x18, 0x02]));
    }
}

/// derived-upstream: eng1n88r 7d4c6ad0 docs/captures/README.md L120–130
/// and `OpenMouse` 518e27c7 docs/wooting-support.md L358–390.
fn both_jobs() -> Vec<u8> {
    [&PAIR[..14], &RUN[..20], &[0x10, 0, 0x18, 2]].concat()
}

fn use_run() -> JobChange {
    JobChange::Use(KeyJob::ByDepth(run()))
}

#[test]
fn add_replace_remove_and_restore_keep_every_other_entry_and_the_original_actions() {
    let mut keyboard = Keyboard::with(&WASD, &PAIR);
    let original = keyboard.read();
    let mut backup = back_up(&original).unwrap();
    assert!(!wooting_jobs(&backup).unwrap().has_dks());
    let mut dialog =
        change_job(keyboard.model(), &mut backup, W.into(), use_run(), later()).unwrap();
    dialog.require_reading(&original);
    let read = confirmed(keyboard.talk(dialog));
    assert_eq!(keyboard.profile.jobs, both_jobs());
    assert_eq!(keyboard.profile.rapids, WASD);
    assert_eq!(depth(&read, W).job, Some(KeyJob::ByDepth(run())));
    assert_eq!(
        changed_jobs(&backup, &read).unwrap(),
        [(W.into(), KeyJob::None)]
    );
    assert_eq!(
        keyboard.changes(),
        [(true, 0x18), (false, 0x35), (false, 0x26)]
    );
    let saved = serde_json::to_vec(&back_up(&read).unwrap()).unwrap();
    let mut before: KeyBackup = serde_json::from_slice(&saved).unwrap();
    assert!(wooting_jobs(&before).unwrap().has_dks());

    let mut walk = run();
    walk.keys[1] = None;
    let change = JobChange::Use(KeyJob::ByDepth(walk));
    let read = confirmed(keyboard.job(&mut before, W, change));
    assert_eq!(
        changed_jobs(&before, &read).unwrap(),
        [(W.into(), KeyJob::ByDepth(run()))]
    );
    assert!(keyboard.profile.jobs.starts_with(&PAIR[..14]));
    confirmed(keyboard.job(&mut before, W, JobChange::Off));
    assert_eq!(keyboard.profile.jobs, PAIR);

    let dialog = restore(keyboard.model(), 0, &mut before, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!(keyboard.profile.jobs, both_jobs());
    let dialog = restore(keyboard.model(), 0, &mut backup, later()).unwrap();
    confirmed(keyboard.talk(dialog));
    assert_eq!(keyboard.profile.jobs, PAIR);
}

#[test]
fn other_firmware_and_other_cables_cannot_install_or_restore_dks() {
    let mut keyboard = Keyboard::with(&[], &RUN);
    let backup = back_up(&keyboard.read()).unwrap();
    assert!(read(keyboard.model(), 0, (VENDOR, 0x1310)).is_none());
    for plug in [Plug::Bluetooth, Plug::Receiver] {
        let mut model = model(PLUS, "60HE+");
        model.plug = plug;
        assert!(!deep::supported(&model));
    }
    for version in [[2, 10, 0], [2, 13, 1], [2, 14, 0], [2, 14, 3], [2, 15, 0]] {
        let mut keyboard = Keyboard::new();
        keyboard.version = version;
        let reading = keyboard.read();
        assert!(reading.jobs.by_depth.is_none());
        assert!(is_refused(&keyboard.job(&mut backup.clone(), W, use_run())));
        let dialog = restore(keyboard.model(), 0, &mut backup.clone(), later()).unwrap();
        assert_eq!(
            keyboard.talk(dialog),
            KeyOutcome::Refused(NotChanged::NoWayBack)
        );
        assert_eq!(keyboard.changes(), []);
    }
}

#[test]
fn second_depth_and_unknown_nested_fields_cannot_be_written_even_from_a_backup() {
    let mut second = RUN.to_vec();
    second.splice(16..16, [0x18, 0x05]);
    (second[1], second[3]) = (0x14, 0x0E);
    let mut extra = RUN.to_vec();
    extra.splice(20..20, [0x50, 0x05]);
    extra[1] = 0x14;
    let mut duplicate = RUN.to_vec();
    duplicate.splice(20..20, [0x40, 0x63]);
    duplicate[1] = 0x14;
    let mut stuck = RUN.to_vec();
    stuck[15] = 0xA8; // W never released.
    let mut layer = RUN.to_vec();
    layer[19] = 1;
    let mut unknown = RUN.to_vec();
    unknown[7] = 0xEA;
    for jobs in [second, extra, duplicate, stuck, layer, unknown] {
        let mut board = Keyboard::with(&[], &jobs);
        let read = board.read();
        assert!(read.jobs.by_depth.is_none());
        assert_eq!(depth(&read, W).job, Some(KeyJob::Other));
        let mut backup = back_up(&read).unwrap();
        assert!(wooting_jobs(&backup).unwrap().has_dks());
        assert!(is_refused(&board.job(&mut backup, W, JobChange::Off)));
        assert!(is_refused(&board.job(&mut backup, S, use_run())));
        assert_eq!(board.changes(), []);
        assert!(Ask::of(&Ask::SetJobs(jobs).report().unwrap(), true).is_none());
        let mut empty = Keyboard::new();
        let dialog = restore(empty.model(), 0, &mut backup, later()).unwrap();
        assert_eq!(
            empty.talk(dialog),
            KeyOutcome::Refused(NotChanged::NoWayBack)
        );
        assert_eq!(empty.changes(), []);
    }
}

#[test]
fn a_stale_reading_or_a_list_changed_just_before_staging_prevents_writes() {
    let mut board = Keyboard::with(&[], &PAIR);
    let original = board.read();
    let mut backup = back_up(&original).unwrap();
    board.profile.jobs.clear();
    for restore_it in [false, true] {
        let mut dialog = if restore_it {
            restore(board.model(), 0, &mut backup, later()).unwrap()
        } else {
            change_job(board.model(), &mut backup, W.into(), use_run(), later()).unwrap()
        };
        dialog.require_reading(&original);
        assert!(matches!(
            board.talk(dialog),
            KeyOutcome::Refused(NotChanged::ReadOnly(_))
        ));
        assert_eq!(board.changes(), []);
    }
    board.profile.jobs = PAIR.to_vec();
    let dialog = change_job(board.model(), &mut backup, W.into(), use_run(), later()).unwrap();
    let mut reads = 0;
    let answer = board.talk_with(dialog, |board, command| {
        if command == 0x34 {
            reads += 1;
            if reads == 2 {
                board.profile.jobs.clear();
            }
        }
    });
    assert!(is_refused(&answer));
    assert_eq!(board.changes(), []);
}

#[test]
fn slot_switches_cannot_save_reload_or_confirm_a_different_profile() {
    for (switch, writes) in [(2, 0), (3, 0), (4, 1), (5, 2), (6, 3)] {
        let mut board = Keyboard::new();
        let mut backup = back_up(&board.read()).unwrap();
        let dialog = change_job(board.model(), &mut backup, W.into(), use_run(), later()).unwrap();
        let mut reads = 0;
        let outcome = board.talk_with(dialog, |board, cmd| {
            if cmd == 0x0B {
                reads += 1;
                if reads == switch {
                    board.active = 1;
                }
            }
        });
        assert_eq!(board.changes().len(), writes);
        if writes == 0 {
            assert_eq!(outcome, KeyOutcome::Refused(NotChanged::OtherProfile));
        } else {
            assert_eq!(outcome, KeyOutcome::NotConfirmed(ReadError::NotReported));
        }
    }
}

#[test]
fn changed_preserved_bytes_or_no_save_answer_are_not_confirmed() {
    // Same decoded keys and jobs, different order of the two raw entries.
    let reversed = [&RUN[..20], &PAIR[..14], &[16, 0, 24, 2]].concat();
    for when in [3, 4] {
        let mut board = Keyboard::with(&[], &PAIR);
        let mut backup = back_up(&board.read()).unwrap();
        let dialog = change_job(board.model(), &mut backup, W.into(), use_run(), later()).unwrap();
        let mut reads = 0;
        let outcome = board.talk_with(dialog, |board, cmd| {
            if cmd == 0x34 {
                reads += 1;
                if reads == when {
                    board.profile.jobs.clone_from(&reversed);
                }
            }
        });
        assert_eq!(outcome, KeyOutcome::NotConfirmed(ReadError::NotReported));
        assert_eq!(board.changes().len(), when - 1);
    }
    let mut board = Keyboard::new();
    let mut backup = back_up(&board.read()).unwrap();
    board.mute_from = 12; // 8 reads, 34, 0B, stage, 0B. No 35 answer.
    assert_eq!(
        board.job(&mut backup, W, use_run()),
        KeyOutcome::NotConfirmed(ReadError::NoReply)
    );
    assert_eq!(board.changes(), [(true, 0x18), (false, 0x35)]);
}

#[test]
fn the_tenth_entry_fits_one_large_report_but_an_eleventh_cannot_be_sent() {
    // derived-upstream: eng1n88r 7d4c6ad0 docs/captures/README.md shows
    // output3 for AdvancedKeys. `OpenMouse` 518e27c7 limits each chunk to ten.
    // Nine existing toggle entries at different matrix positions.
    let toggles: Vec<_> = (0..9)
        .flat_map(|at| [0x0A, 8, 0x1A, 2, 8, 1, 0x40, at, 0x48, 0])
        .collect();
    let jobs = [toggles.as_slice(), &[16, 0, 24, 9]].concat();
    let mut board = Keyboard::with(&[], &jobs);
    let mut backup = back_up(&board.read()).unwrap();
    confirmed(board.job(&mut backup, W, use_run()));
    let expected = [toggles.as_slice(), &RUN[..20], &[16, 0, 24, 10]].concat();
    assert_eq!(board.profile.jobs, expected);
    let changes: Vec<_> = board.sent.iter().filter(|s| s[3] == 0x18).collect();
    assert_eq!(changes.len(), 1);
    assert_eq!((changes[0][0], changes[0].len()), (3, 255));
    assert!(is_refused(&board.job(&mut backup, S, use_run())));
    assert_eq!(board.changes(), []);
    assert_eq!(board.profile.jobs, expected);
    let eleven = [
        toggles.as_slice(),
        &[0x0A, 8, 0x1A, 2, 8, 1, 0x40, 9, 0x48, 0],
        &RUN[..20],
        &[16, 0, 24, 11],
    ]
    .concat();
    assert!(Ask::of(&Ask::SetJobs(eleven).report().unwrap(), true).is_none());
    let dialog = restore(board.model(), 0, &mut backup, later()).unwrap();
    confirmed(board.talk(dialog));
    assert_eq!(board.profile.jobs, jobs);
}

#[test]
fn all_four_bindings_and_single_taps_use_their_own_two_bits() {
    // derived-upstream: `OpenMouse` 518e27c7 docs/wooting-support.md L365-373.
    // W down then up, A tapped at the start, S at full press, D at release.
    use dc_core::by_depth::DepthDoes::Tap;
    let key = |usage, does| {
        Some(DepthKey {
            key: KeyStroke::new(0, usage).unwrap(),
            does,
        })
    };
    let keys = [
        run().keys[0],
        key(0x04, [Tap, Nothing, Nothing, Nothing]),
        key(0x16, [Nothing, Tap, Nothing, Nothing]),
        key(0x07, [Nothing, Nothing, Nothing, Tap]),
    ];
    let job = ByDepth { keys, points: None };
    let mut board = Keyboard::new();
    let mut backup = back_up(&board.read()).unwrap();
    let reading = confirmed(board.job(&mut backup, W, JobChange::Use(KeyJob::ByDepth(job))));
    let mut expected = RUN;
    expected[6..10].copy_from_slice(&[0x17, 0x01, 0x13, 0x04]);
    expected[12..16].copy_from_slice(&[0x0D, 0x30, 0, 0xC2]);
    assert_eq!(board.profile.jobs, expected);
    assert_eq!(depth(&reading, W).job, Some(KeyJob::ByDepth(job)));
}

#[test]
fn the_generic_constructor_refuses_dks_and_the_scoped_frame_only_fits_a_plus() {
    use crate::input::Frame;
    // observed: RUN from eng1n88r 7d4c6ad0 docs/captures/README.md L124.
    let bytes = Ask::SetJobs(RUN.to_vec()).report().unwrap();
    let plus = Keyboard::new().model();
    assert!(Frame::new(Family::Wooting, bytes.clone()).is_err());
    assert!(!guard::allowed(Family::Wooting, &bytes));
    for version in [None, Some([2, 14, 0]), Some([2, 15, 1])] {
        assert!(Frame::wooting(plus, version, bytes.clone()).is_err());
    }
    let firmware = Some([2, 14, 1]);
    let frame = Frame::wooting(plus, firmware, bytes.clone()).unwrap();
    let ordinary = Frame::new(
        Family::Wooting,
        Ask::SetJobs(PAIR.to_vec()).report().unwrap(),
    )
    .unwrap();
    for model in crate::input::models() {
        let fits = model.vendor == VENDOR && matches!(model.product, 0x1320..=0x1322);
        assert_eq!(frame.fits_wooting(model), fits, "{}", model.name);
        assert_eq!(Frame::wooting(model, firmware, bytes.clone()).is_ok(), fits);
        assert!(ordinary.fits_wooting(model));
    }
}

#[test]
fn a_mixed_restore_checks_its_list_and_slot_before_any_setting_is_written() {
    let mut original = Keyboard::with(&WASD, &RUN);
    let stored = back_up(&original.read()).unwrap();
    for slot_change in [false, true] {
        let mut board = Keyboard::new();
        let dialog = restore(board.model(), 0, &mut stored.clone(), later()).unwrap();
        let mut active = 0;
        let mut lists = 0;
        let answer = board.talk_with(dialog, |board, cmd| {
            if cmd == 0x0B {
                active += 1;
                if active == 3 && slot_change {
                    board.active = 1;
                }
            } else if cmd == 0x34 {
                lists += 1;
                if lists == 2 && !slot_change {
                    board.profile.jobs = PAIR.to_vec();
                }
            }
        });
        assert!(matches!(answer, KeyOutcome::Refused(_)));
        assert_eq!(board.changes(), []);
    }
}

#[test]
fn a_save_that_did_not_persist_may_still_have_left_a_different_job_in_ram() {
    let mut board = Keyboard::new();
    let mut backup = back_up(&board.read()).unwrap();
    let dialog = change_job(board.model(), &mut backup, W.into(), use_run(), later()).unwrap();
    let result = board.talk_with(dialog, |board, cmd| {
        if cmd == 0x35 {
            board.deaf = true;
        }
    });
    assert_eq!(board.jobs, RUN);
    assert_eq!(board.profile.jobs, [] as [u8; 0]);
    assert_eq!(result, KeyOutcome::NotConfirmed(ReadError::NotReported));
    assert_eq!(board.changes(), [(true, 0x18), (false, 0x35)]);
}

#[test]
fn an_unknown_or_too_small_report_cannot_authorise_a_change() {
    // Derived from the Wooting report sizes. The combination needs more than
    // the 26 bytes left in report 1 even when the OS has padded the buffer.
    for number in [0x7F, 1] {
        let mut board = Keyboard::with(&[], &both_jobs());
        let mut backup = back_up(&board.read()).unwrap();
        let mut dialog = change_job(
            board.model(),
            &mut backup,
            W.into(),
            JobChange::Off,
            later(),
        )
        .unwrap();
        while let Some(turn) = dialog.next() {
            let sent = turn.frame.unwrap();
            board.respond(sent.bytes());
            let mut reply = board.waiting.pop_front().unwrap();
            if reply[3] == 0x34 {
                reply[0] = number;
            }
            dialog.answer(&reply);
        }
        assert_eq!(
            dialog.outcome(),
            KeyOutcome::NotRead(ReadError::NotReported)
        );
    }
}

/// Where the captured mod-tap keys are: row 4, column 13.
const MOD_KEY: u8 = 4 * 21 + 13;

// observed: 60HE+, firmware 2.14.1 (`eng1n88r/wooting` 7d4c6ad0, `docs/captures/README.md` L103-L105, "Advanced keys (0x18) - the user's mod-tap keys"): an
// entry of the list is `{2: {1: tap, 2: hold}, 8: key, 9: 0}`; one of five was the tap code 0x4F with the hold code 0x68 on matrix 141. The same two numbers of the
// message are `AKC_ModTapItem` in Wootility 5.4.2 (`OpenMouse-Project/keyboard-protocol` 518e27c7, `docs/wooting-support.md`).
const MOD_TAP_LIST: [u8; 17] = [
    0x0A, 0x0B, 0x12, 0x04, 0x08, 0x4F, 0x10, 0x68, 0x40, 0x8D, 0x01, 0x48, 0x00, 0x10, 0x00, 0x18,
    0x01,
];

fn with_the_mod_key(jobs: &[u8]) -> Keyboard {
    let mut keyboard = Keyboard::with(&[], jobs);
    keyboard.codes[usize::from(MOD_KEY)] = 0x68;
    keyboard
}

fn mod_tap(tap: KeyStroke) -> KeyJob {
    KeyJob::TapHold { tap, within: 0 }
}

#[test]
fn a_mod_tap_of_the_makers_app_is_shown_without_a_time() {
    let mut keyboard = with_the_mod_key(&MOD_TAP_LIST);
    let reading = keyboard.read();
    // Code 0x4F is the arrow to the right.
    let right = KeyStroke::new(0, 0x4F + 3).unwrap();
    assert_eq!(depth(&reading, MOD_KEY).job, Some(mod_tap(right)));
    assert!(reading.jobs.tap_hold && reading.jobs.own_tap_time);
}

#[test]
fn a_mod_tap_is_the_captured_message_and_goes_away_again() {
    let mut keyboard = with_the_mod_key(&[]);
    let mut backup = back_up(&keyboard.read()).unwrap();
    let right = KeyStroke::new(0, 0x4F + 3).unwrap();
    let reading = confirmed(keyboard.job(&mut backup, MOD_KEY, JobChange::Use(mod_tap(right))));
    assert_eq!(keyboard.profile.jobs, MOD_TAP_LIST);
    assert_eq!(depth(&reading, MOD_KEY).job, Some(mod_tap(right)));
    assert_eq!(changed_jobs(&backup, &reading).unwrap().len(), 1);
    confirmed(keyboard.job(&mut backup, MOD_KEY, JobChange::Off));
    assert_eq!(keyboard.read().raw_depths, backup.depths());
    // A time cannot be chosen: its unit is not known.
    let timed = JobChange::Use(KeyJob::TapHold {
        tap: right,
        within: 200,
    });
    let model = keyboard.model();
    assert_eq!(
        change_job(model, &mut backup, MOD_KEY.into(), timed, later()).err(),
        Some(NotChanged::NotPossible)
    );
}

#[test]
fn a_mod_tap_with_a_time_or_another_held_key_stays_as_it_is() {
    // A third number in the message, a time.
    let mut timed = MOD_TAP_LIST.to_vec();
    timed.splice(8..8, [0x18, 0x05]);
    (timed[1], timed[3]) = (0x0D, 0x06);
    // Holds another key than its own.
    let mut other = MOD_TAP_LIST.to_vec();
    other[7] = 0x67;
    for list in [timed, other] {
        let mut keyboard = with_the_mod_key(&list);
        let reading = keyboard.read();
        assert_eq!(depth(&reading, MOD_KEY).job, Some(KeyJob::Other));
        let mut backup = back_up(&reading).unwrap();
        assert!(is_refused(&keyboard.job(
            &mut backup,
            MOD_KEY,
            JobChange::Off
        )));
        assert_eq!(keyboard.profile.jobs, list);
    }
}
