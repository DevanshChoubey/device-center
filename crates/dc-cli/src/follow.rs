//! `dc watch` and `dc record`: print a line on every change until Ctrl-C, and for `record`
//! write the device's frames to a fixture file.

use std::fs::File;
use std::io::{self, BufWriter, Write as _};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use dc_api::DeviceSnapshot;
use dc_api::frames::{FrameRecord, recording_header, recording_line};
use dc_core::DeviceId;

use crate::app::{App, on_interrupt};
use crate::{Failure, find, render, say};

/// How often the loop looks for frames when nothing else wakes it.
const TICK: Duration = Duration::from_millis(200);

/// The fixture being written by `dc record`.
struct Recording {
    out: BufWriter<File>,
    /// The link being recorded: the first one seen for the device.
    link: Option<u32>,
    lines: usize,
    later_links: bool,
    /// The device's name as the system reports it, to warn if it appears inside a frame.
    name: Option<Vec<u8>>,
    name_in_frames: bool,
}

impl Recording {
    fn create(path: &Path, s: &DeviceSnapshot) -> Result<Self, Failure> {
        let file = File::create(path)
            .map_err(|e| Failure::new(1, format!("Cannot create {}: {e}", path.display())))?;
        let mut out = BufWriter::new(file);
        out.write_all(recording_header(s.model).as_bytes())?;
        out.flush()?;
        Ok(Self {
            out,
            link: None,
            lines: 0,
            later_links: false,
            name: s
                .name
                .as_ref()
                .map(|n| n.as_bytes().to_vec())
                .filter(|n| !n.is_empty()),
            name_in_frames: false,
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
        if let Some(name) = &self.name
            && r.bytes.windows(name.len()).any(|w| w == name.as_slice())
        {
            self.name_in_frames = true;
        }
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
        if self.name_in_frames {
            lines.push(
                "The device's name appears inside a frame; replace those bytes before sharing."
                    .to_owned(),
            );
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

/// Prints the device's state, then a line for every change, until Ctrl-C. With `record`, also
/// writes the device's frames there.
pub(crate) fn watch(app: &App, query: &str, record: Option<&Path>) -> Result<u8, Failure> {
    let interrupted = on_interrupt(std::sync::Arc::clone(&app.wake))?;
    let s = find(app, query)?;
    let mut recording = record.map(|p| Recording::create(p, &s)).transpose()?;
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
        let Some(now) = app.device(s.id) else {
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
    if let (Some(rec), Some(path)) = (recording.as_mut(), record) {
        if let Some(frames) = app.frames.as_ref() {
            while let Ok(r) = frames.try_recv() {
                rec.take(s.id, &r)?;
            }
        }
        let mut err = io::stderr().lock();
        for line in rec.summary(path, app.dropped.load(Ordering::Relaxed)) {
            writeln!(err, "{line}")?;
        }
    }
    Ok(0)
}
