//! Synthetic service replay. RUN and PAIR are the 60HE+ examples from
//! `eng1n88r/wooting` 7d4c6ad0, docs/captures/README.md L120–130, as in
//! `dc-protocol/src/input/wooting/tests.rs` and `tests/jobs.rs`. Joined lists and faults are derived.

use std::fs;

use dc_core::by_depth::DepthDoes::{LetGo, Nothing, Press};
use dc_core::by_depth::{ByDepth, DepthKey, DepthPoints};

use super::*;

const W: KeyPosition = KeyPosition(44);
const PAIR: [u8; 18] = [
    0x0A, 0x0C, 0x2A, 0x06, 0x08, 0x63, 0x10, 0x04, 0x18, 0x00, 0x40, 0x61, 0x48, 0x00, 0x10, 0x00,
    0x18, 0x01,
];
const RUN: [u8; 24] = [
    0x0A, 0x12, 0x0A, 0x0C, 0x0A, 0x04, 0x17, 0x64, 0xFF, 0xFF, 0x12, 0x04, 0xA9, 0xA4, 0xA8, 0xAA,
    0x40, 0x42, 0x48, 0x00, 0x10, 0x00, 0x18, 0x01,
];

fn run() -> ByDepth {
    let walk = DepthKey {
        key: KeyStroke::new(0, 0x1A).unwrap(),
        does: [Press, Nothing, Nothing, LetGo],
    };
    let shift = DepthKey {
        key: KeyStroke::new(2, 0).unwrap(),
        does: [LetGo, Press, LetGo, LetGo],
    };
    ByDepth {
        points: None,
        keys: [Some(walk), Some(shift), None, None],
    }
}

fn change(job: ByDepth) -> JobChange {
    JobChange::Use(KeyJob::ByDepth(job))
}

impl Rig {
    fn job(&self, what: JobChange) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.set_job(self.id, W, what).wait()
    }

    fn file(&self) -> std::path::PathBuf {
        self.dir
            .path()
            .join("key-backups")
            .join(format!("{}-0.json", self.id))
    }

    fn written(&self) -> usize {
        self.keyboard.with(|k| k.writes)
    }

    fn restore(&self) -> Result<WriteOutcome, ApiError> {
        self.clock.advance(2_000);
        self.service.restore_keys(self.id).wait()
    }

    fn refresh_keys(&self) {
        self.service.read_keys(self.id).wait().unwrap();
    }
}

#[test]
fn the_new_job_goes_beside_the_original_pair_and_taking_it_off_preserves_the_pair() {
    for product in 0x1320..=0x1322 {
        let keyboard = Keyboard::default();
        keyboard.with(|k| {
            k.product = Some(product);
            k.jobs = PAIR.to_vec();
        });
        let r = on(keyboard, tempfile::tempdir().unwrap());
        r.keyboard.with(|k| k.before_write = Some(r.file()));
        r.refresh_keys();
        assert!(r.keys().jobs.by_depth.is_some());
        let snapshot = r.service.snapshots().remove(0);
        assert!(
            snapshot
                .jobs_not_tried()
                .unwrap()
                .contains("with Device Center")
        );
        assert_eq!(r.job(change(run())), Ok(WriteOutcome::Confirmed));
        let both = [&PAIR[..14], &RUN[..20], &[0x10, 0, 0x18, 2]].concat();
        r.keyboard.with(|k| {
            assert_eq!(k.jobs, both);
            assert_eq!((k.writes, k.stored, k.reloaded), (1, 1, 1));
        });
        assert_eq!(r.keys().job(W), Some(KeyJob::ByDepth(run())));
        assert_eq!(r.keys().changed_jobs, [(W, KeyJob::None)]);
        assert_eq!(r.job(JobChange::Off), Ok(WriteOutcome::Confirmed));
        r.keyboard.with(|k| assert_eq!(k.jobs, PAIR));
        assert_eq!(r.keys().job(W), Some(KeyJob::None));
        assert_eq!(r.keys().changed_jobs, []);
    }
}

#[test]
fn a_preexisting_job_is_restorable_after_restart() {
    let r = rig();
    r.keyboard.with(|k| k.jobs = RUN.to_vec());
    let mut edited = run();
    edited.keys[1] = None;
    assert_eq!(r.job(change(edited)), Ok(WriteOutcome::Confirmed));
    assert_eq!(r.keys().changed_jobs, [(W, KeyJob::ByDepth(run()))]);
    drop(r.service);
    let new = on(r.keyboard, r.dir);
    new.clock.advance(10_000);
    assert_eq!(new.restore(), Ok(WriteOutcome::Confirmed));
    new.keyboard.with(|k| assert_eq!(k.jobs, RUN));
    assert_eq!(new.written(), 2);
}

#[test]
fn stuck_keys_unknown_depths_and_other_models_stay_locked() {
    let r = rig();
    let mut stuck = run();
    stuck.keys[0].as_mut().unwrap().does = [Press, Nothing, LetGo, Nothing];
    let mut points = run();
    points.points = Some(DepthPoints {
        first: PressDepth(80),
        second: PressDepth(300),
    });
    for invalid in [stuck, points] {
        assert!(r.job(change(invalid)).is_err());
    }
    assert!(!r.file().exists());
    let mut unknown = RUN.to_vec();
    unknown.splice(16..16, [0x18, 5]);
    (unknown[1], unknown[3]) = (0x14, 0x0e);
    r.keyboard.with(|k| k.jobs = unknown);
    r.refresh_keys();
    assert!(r.keys().jobs.by_depth.is_none());
    assert!(r.job(JobChange::Off).is_err());
    assert!(r.job(change(run())).is_err());
    assert_eq!(r.written(), 0);

    for (product, version) in [
        (0x1310, [2, 14, 1]),
        (0x1340, [2, 14, 1]),
        (0x1320, [2, 15, 0]),
    ] {
        let keyboard = Keyboard::default();
        keyboard.with(|k| {
            k.product = Some(product);
            k.firmware = Some(version);
            k.jobs = RUN.to_vec();
        });
        let r = on(keyboard, tempfile::tempdir().unwrap());
        r.refresh_keys();
        assert!(r.keys().jobs.by_depth.is_none());
        assert!(r.job(JobChange::Off).is_err());
        assert!(r.job(change(run())).is_err());
        assert_eq!(r.written(), 0);
    }
}

#[test]
fn stale_before_backup_or_inside_the_transaction_never_overwrites_another_job() {
    for with_copy in [false, true] {
        let r = rig();
        if with_copy {
            assert_eq!(r.job(change(run())), Ok(WriteOutcome::Confirmed));
        }
        r.refresh_keys();
        r.keyboard.with(|k| k.jobs = PAIR.to_vec());
        let request = if with_copy {
            JobChange::Off
        } else {
            change(run())
        };
        assert!(r.job(request).is_err());
        assert_eq!(r.written(), usize::from(with_copy));
        r.keyboard.with(|k| assert_eq!(k.jobs, PAIR));
        if with_copy {
            assert!(r.is_old());
            assert!(r.job(change(run())).is_err());
        }
    }
}

#[test]
fn a_job_that_was_not_read_back_never_authorizes_a_restore_or_a_retry() {
    for fault in 0..4 {
        let r = rig();
        r.keyboard.with(|k| match fault {
            0 => k.job_fault = JobFault::SwitchProfile,
            1 => k.job_fault = JobFault::Ignore,
            2 => k.after_reload = Some(Vec::new()),
            _ => k.live_after_write = true,
        });
        assert_eq!(r.job(change(run())), Ok(WriteOutcome::NotConfirmed));
        assert_eq!(r.written(), 1);
        assert!(matches!(
            r.keys().change,
            Some(KeyWrite::NotConfirmed { .. })
        ));
        let backup: serde_json::Value =
            serde_json::from_slice(&fs::read(r.file()).unwrap()).unwrap();
        assert!(backup.get("wooting_jobs").is_none());
        r.keyboard.with(|k| {
            assert_eq!(k.open, 0);
            if matches!(fault, 0 | 3) {
                assert_eq!((k.stored, k.reloaded), (0, 0));
            }
        });
    }
}

#[test]
fn shutdown_immediately_after_staging_does_not_skip_the_first_check_for_other_programs() {
    let r = rig();
    r.keyboard.with(|k| {
        k.stop_after_stage = Some(Arc::clone(&r.service.shared));
        k.live_after_write = true;
    });
    let _ = r.job(change(run()));
    r.keyboard.with(|k| {
        assert_eq!((k.writes, k.stored, k.reloaded), (1, 0, 0));
        // No further question, even about the profile, after the unsolicited report.
        assert!(k.waiting.is_empty());
    });
}

#[test]
fn a_failed_save_requires_a_reload_before_the_original_counts_as_restored() {
    let r = rig();
    r.keyboard.with(|k| k.job_fault = JobFault::Ignore);
    assert_eq!(r.job(change(run())), Ok(WriteOutcome::NotConfirmed));
    r.keyboard.with(|k| {
        assert_eq!(k.jobs, [] as [u8; 0]);
        assert_eq!(k.pending_jobs, RUN);
        k.job_fault = JobFault::None;
    });
    drop(r.service);
    let new = on(r.keyboard, r.dir);
    new.refresh_keys();
    assert!(new.keys().cut_off);
    assert_eq!(new.restore(), Ok(WriteOutcome::Confirmed));
    new.keyboard.with(|k| {
        assert_eq!((k.writes, k.reloaded), (1, 1));
        assert_eq!(k.pending_jobs, [] as [u8; 0]);
    });
    assert!(!new.keys().cut_off);
}

#[test]
fn external_changes_legacy_copies_and_modified_checks_cannot_replace_the_list() {
    for fault in 0..7 {
        let r = rig();
        assert_eq!(r.job(change(run())), Ok(WriteOutcome::Confirmed));
        let mut backup: serde_json::Value =
            serde_json::from_slice(&fs::read(r.file()).unwrap()).unwrap();
        assert!(backup.get("wooting_jobs").is_some());
        match fault {
            0 => {
                backup.as_object_mut().unwrap().remove("wooting_jobs");
            }
            1 => backup["wooting_jobs"] = serde_json::json!(vec![0; 32]),
            2 => r
                .keyboard
                .with(|k| k.jobs = [&PAIR[..14], &RUN[..20], &[0x10, 0, 0x18, 2]].concat()),
            3 => r.keyboard.with(|k| k.firmware = Some([2, 15, 0])),
            4 => r.keyboard.with(|k| k.jobs = PAIR.to_vec()),
            5 => {
                r.keyboard.with(|k| k.jobs = PAIR.to_vec());
                backup.as_object_mut().unwrap().remove("wooting_jobs");
            }
            _ => backup["wooting_jobs"] = serde_json::json!("damaged"),
        }
        fs::write(r.file(), serde_json::to_vec(&backup).unwrap()).unwrap();
        r.refresh_keys();
        assert!(matches!(r.restore(), Err(ApiError::Refused { .. })));
        if matches!(fault, 4 | 5) {
            let result = r.service.set_job(r.id, A, JobChange::Off).wait();
            assert!(
                matches!(result, Err(ApiError::Refused { reason }) if reason.contains("Wootility"))
            );
        }
        assert_eq!(r.written(), 1);
    }
}

#[test]
fn copying_a_verified_backup_to_another_keyboard_never_authorizes_a_restore() {
    let r = rig();
    assert_eq!(r.job(change(run())), Ok(WriteOutcome::Confirmed));
    let file = r.file();
    drop(r.service);
    r.keyboard.with(|k| k.identity = Some(1));
    let new = on(r.keyboard, r.dir);
    assert_ne!(new.id, r.id);
    fs::copy(file, new.file()).unwrap();
    new.clock.advance(10_000);
    assert!(matches!(new.restore(), Err(ApiError::Refused { .. })));
    assert_eq!(new.written(), 1);
}

#[test]
fn legacy_copies_on_other_models_can_still_restore_an_ordinary_pair() {
    let keyboard = Keyboard::default();
    keyboard.with(|k| k.product = Some(0x1310));
    let r = on(keyboard, tempfile::tempdir().unwrap());
    let pair = JobChange::Use(KeyJob::LastWins {
        with: KeyPosition(66),
    });
    assert_eq!(
        r.service.set_job(r.id, A, pair).wait(),
        Ok(WriteOutcome::Confirmed)
    );
    r.keyboard.with(|k| assert_eq!(k.jobs, PAIR));
    let mut backup: serde_json::Value =
        serde_json::from_slice(&fs::read(r.file()).unwrap()).unwrap();
    backup.as_object_mut().unwrap().remove("wooting_jobs");
    fs::write(r.file(), serde_json::to_vec(&backup).unwrap()).unwrap();
    assert_eq!(r.restore(), Ok(WriteOutcome::Confirmed));
    r.keyboard.with(|k| assert_eq!(k.jobs, [] as [u8; 0]));
}

#[test]
fn a_lost_copy_after_staging_reports_the_confirmed_job_without_retrying_or_replacing_the_file() {
    let r = rig();
    r.keyboard.with(|k| {
        k.before_write = Some(r.file());
        k.job_fault = JobFault::DamageBackup;
    });
    let change = r.job(change(run()));
    assert!(
        matches!(change, Err(ApiError::Refused { reason }) if reason.contains("confirmed the change"))
    );
    assert_eq!(r.keys().job(W), Some(KeyJob::ByDepth(run())));
    assert!(r.restore().is_err());
    assert_eq!(r.written(), 1);
    assert_eq!(fs::read(r.file()).unwrap(), b"unreadable copy");
}

#[test]
fn a_missing_lock_unwritable_copy_or_busy_device_prevents_writes() {
    for fault in 0..3 {
        let r = rig();
        let lock = r.dir.path().join("input-devices.lock");
        let mut hold = None;
        match fault {
            0 => {
                if lock.is_file() {
                    fs::remove_file(&lock).unwrap();
                }
                fs::create_dir(lock).unwrap();
            }
            1 => fs::write(r.dir.path().join("key-backups"), b"file").unwrap(),
            _ => {
                let file = fs::File::create(lock).unwrap();
                file.try_lock().unwrap();
                hold = Some(file);
            }
        }
        assert!(r.job(change(run())).is_err());
        assert_eq!(r.written(), 0);
        drop(hold);
    }
}

#[test]
fn a_mod_tap_is_given_kept_beside_the_other_jobs_and_taken_off_byte_for_byte() {
    let r = rig();
    r.keyboard.with(|k| k.jobs = PAIR.to_vec());
    r.refresh_keys();
    let job = KeyJob::TapHold {
        tap: KeyStroke::new(0, 0x29).unwrap(),
        within: 0, // Wootility's own time.
    };
    let done = Ok(WriteOutcome::Confirmed);
    assert_eq!(r.job(JobChange::Use(job)), done);
    assert!(r.keys().changed_jobs.iter().any(|(p, _)| *p == W));
    let list = r.keyboard.with(|k| k.jobs.clone());
    // The pair's own entry, which is the first 14 bytes of the list.
    let pair = &PAIR[..14];
    assert!(list.windows(14).any(|w| w == pair), "{list:02X?}");
    assert!(list.len() > PAIR.len());
    assert_eq!(r.job(JobChange::Off), done);
    assert_eq!(r.keyboard.with(|k| k.jobs.clone()), PAIR);
}
