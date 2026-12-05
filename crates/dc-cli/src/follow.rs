//! `dcx watch` and `dcx record`: print a line on every change until Ctrl-C, and for `record`
//! write the device's frames to a fixture file.

use std::fs::File;
use std::io::{self, BufWriter, Write as _};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use dc_api::frames::{
    FrameRecord, RecordedFrom, recording_header_with, recording_line, with_unmasked_warning,
};
use dc_api::{DeviceSnapshot, json};
use dc_core::DeviceId;

use crate::app::{App, on_interrupt};
use crate::{Failure, find, render, say};

/// How often the loop looks for frames when nothing else wakes it.
const TICK: Duration = Duration::from_millis(200);
/// How long to wait, once the links are closed, for the last frames (a frame held back for its
/// end byte is recorded when its link closes).
const DRAIN: Duration = Duration::from_millis(500);

/// The fixture being written by `dcx record`.
struct Recording {
    out: BufWriter<File>,
    /// The link being recorded: the first one seen for the device.
    link: Option<u32>,
    lines: usize,
    later_links: bool,
    /// Addresses and names masked inside frames.
    masked: u32,
    /// Addresses and names that could not be confirmed fully masked: found where they could not
    /// be masked, or in a paired-host list that could not be walked to its end (blanked).
    unmasked: u32,
}

impl Recording {
    fn create(
        path: &Path,
        s: &DeviceSnapshot,
        from: RecordedFrom,
        protocol: Option<&str>,
    ) -> Result<Self, Failure> {
        let file = File::create(path)
            .map_err(|e| Failure::new(1, format!("Cannot create {}: {e}", path.display())))?;
        let mut out = BufWriter::new(file);
        out.write_all(recording_header_with(s.model, from, protocol).as_bytes())?;
        out.flush()?;
        Ok(Self {
            out,
            link: None,
            lines: 0,
            later_links: false,
            masked: 0,
            unmasked: 0,
        })
    }

    fn take(&mut self, device: DeviceId, r: &FrameRecord) -> Result<(), Failure> {
        if r.device != device {
            return Ok(());
        }
        let link = *self.link.get_or_insert(r.link);
        if r.link != link {
            self.later_links = true;
            return Ok(());
        }
        self.masked = self.masked.saturating_add(r.masked);
        self.unmasked = self.unmasked.saturating_add(r.unmasked);
        self.out.write_all(recording_line(r).as_bytes())?;
        self.out.flush()?;
        self.lines = self.lines.saturating_add(1);
        Ok(())
    }

    /// What to tell the person recording once it ends.
    fn summary(&self, path: &Path, dropped: usize) -> Vec<String> {
        let mut lines = vec![format!(
            "Wrote {} frames to {}. Fill in the firmware, os and date lines, and check every \
             line for personal data before committing it.",
            self.lines,
            path.display()
        )];
        if self.later_links {
            lines.push(
                "The link dropped and reopened; only the first link was recorded.".to_owned(),
            );
        }
        if self.masked > 0 {
            lines.push(format!(
                "{} Bluetooth addresses and device names inside frames were masked.",
                self.masked
            ));
        }
        if self.unmasked > 0 {
            lines.push(format!(
                "{} Bluetooth addresses or device names could not be confirmed fully \
                 masked; the file says so in a `# warning:` line. Check it by hand before \
                 sharing.",
                self.unmasked
            ));
        }
        if dropped > 0 {
            lines.push(format!(
                "{dropped} frames came faster than they could be written and are missing; \
                 record again."
            ));
        }
        lines
    }
}

/// `dcx watch`: prints the device's state, then a line for every change, until Ctrl-C.
pub(crate) fn watch(app: &App, query: &str, json: bool) -> Result<u8, Failure> {
    if json {
        return watch_json(app, query);
    }
    follow(app, query, None)?;
    Ok(0)
}

/// `dcx watch --json`: the whole device as one line, now and after every change.
fn watch_json(app: &App, query: &str) -> Result<u8, Failure> {
    let interrupted = on_interrupt(std::sync::Arc::clone(&app.wake))?;
    let id = find(app, query)?.id;
    let mut last = String::new();
    while !interrupted.load(Ordering::SeqCst) {
        let now = app.device(id);
        app.still_there()?;
        let Some(now) = now else {
            say(&json::removed(id))?;
            break;
        };
        let line = json::device(&now);
        if line != last {
            say(&line)?;
            last = line;
        }
        app.wake.wait(TICK);
    }
    Ok(0)
}

/// `dcx record`: like watch, writing the device's frames to `path`. Stops the manager (closing the
/// links flushes the last frames), then finishes the file.
pub(crate) fn record(app: App, query: &str, path: &Path) -> Result<u8, Failure> {
    let followed = follow(&app, query, Some(path));
    let (frames, dropped) = app.stop();
    let Some((mut rec, device)) = followed? else {
        return Ok(0);
    };
    if let Some(frames) = frames {
        drain(&frames, &mut rec, device)?;
    }
    rec.out.flush()?;
    if rec.unmasked > 0 {
        let text = std::fs::read_to_string(path)?;
        std::fs::write(path, with_unmasked_warning(&text, rec.unmasked))?;
    }
    let mut err = io::stderr().lock();
    for line in rec.summary(path, dropped) {
        writeln!(err, "{line}")?;
    }
    Ok(0)
}

/// Takes the frames still queued, waiting up to [`DRAIN`] for each.
fn drain(
    frames: &Receiver<FrameRecord>,
    rec: &mut Recording,
    device: DeviceId,
) -> Result<(), Failure> {
    loop {
        match frames.recv_timeout(DRAIN) {
            Ok(r) => rec.take(device, &r)?,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

/// The watch loop; with `record`, the recording so far and the device.
fn follow(
    app: &App,
    query: &str,
    record: Option<&Path>,
) -> Result<Option<(Recording, DeviceId)>, Failure> {
    let interrupted = on_interrupt(std::sync::Arc::clone(&app.wake))?;
    let s = find(app, query)?;
    let mut recording = record
        .map(|p| {
            let protocol = app.own()?.protocol_header(&s.id);
            Recording::create(p, &s, app.recorded_from, protocol)
        })
        .transpose()?;
    let verb = if recording.is_some() {
        "Recording"
    } else {
        "Watching"
    };
    say(&format!(
        "{verb} {}. Press Ctrl-C to stop.",
        render::name(&s)
    ))?;
    let mut header = render::header(&s);
    let mut lines = render::status_lines(&s);
    say(&header)?;
    for (label, text) in &lines {
        say(&render::value_line(label, text))?;
    }
    while !interrupted.load(Ordering::SeqCst) {
        app.wake.wait(TICK);
        if let (Some(rec), Some(frames)) = (recording.as_mut(), app.frames.as_ref()) {
            while let Ok(r) = frames.try_recv() {
                rec.take(s.id, &r)?;
            }
        }
        let now = app.device(s.id);
        app.still_there()?;
        let Some(now) = now else {
            say("The device is no longer paired.")?;
            break;
        };
        let time = render::clock_time(app.clock.now());
        let new_header = render::header(&now);
        if new_header != header {
            say(&format!("{time}  {new_header}"))?;
            header = new_header;
        }
        let new_lines = render::status_lines(&now);
        for (label, text) in &new_lines {
            if !lines.contains(&(label.clone(), text.clone())) {
                say(&format!("{time}{}", render::value_line(label, text)))?;
            }
        }
        lines = new_lines;
    }
    Ok(recording.map(|rec| (rec, s.id)))
}
