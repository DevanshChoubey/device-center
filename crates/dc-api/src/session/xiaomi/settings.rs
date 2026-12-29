// Ported from BudsLink (https://github.com/maniacx/BudsLink), redmiBuds/redmiBudsSocket.js
// (`_sendInitializationRequests` :323-364), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Expressions also found in Gadgetbridge (AGPL-3.0); see NOTICE.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! Reading the settings: all in one request, and one at a time when that has no answer.

use std::time::Duration;

use dc_core::{Freshness, ReadError};
use dc_protocol::xiaomi::messages::{Config, ConfigValue, Request};
use tokio::time::Instant;
use tracing::debug;

use super::values::{Parsed, no_reply, parse, set_error};
use super::{Asked, Session, Stop};
use crate::REPLY_WAIT;
use crate::session::reading::observe;

/// How long one setting asked for alone may take, after the request for all had [`REPLY_WAIT`].
/// Ours: the logged answers come within 0.1 s, and silent earbuds should not hold the page long.
const ALONE_WAIT: Duration = Duration::from_secs(2);

impl Session {
    /// Reads every setting the model has, unless a write is reading one.
    pub(super) async fn ask_settings(&mut self) -> Result<(), Stop> {
        let Some(model) = self.model else {
            return Ok(());
        };
        if self.write.is_some() {
            return Ok(());
        }
        let caps = model.caps;
        let configs: Vec<Config> = [
            (caps.gestures, Config::Gestures),
            (model.auto_answer(), Config::AutoAnswer),
            (!caps.eq_presets.is_empty(), Config::EqPreset),
            (caps.noise_control, Config::NoiseControl),
            (model.auto_noise(), Config::AutoNoise),
            (caps.low_latency, Config::LowLatency),
        ]
        .into_iter()
        .filter_map(|(has, config)| has.then_some(config))
        .collect();
        if configs.is_empty() {
            return Ok(());
        }
        self.ask_for(configs, REPLY_WAIT).await
    }

    async fn ask_for(&mut self, configs: Vec<Config>, wait: Duration) -> Result<(), Stop> {
        let seq = self.send(Request::Get(configs.clone())).await?;
        self.read = Instant::now().checked_add(wait).map(|due| Asked {
            seq,
            what: configs,
            due,
        });
        Ok(())
    }

    /// Asks for the next setting that is to be asked for alone.
    pub(super) async fn ask_next_alone(&mut self) -> Result<(), Stop> {
        match self.alone.pop_front() {
            Some(config) => self.ask_for(vec![config], ALONE_WAIT).await,
            None => Ok(()),
        }
    }

    /// The settings read had no answer. Several asked for together are asked for one at a time.
    pub(super) async fn settings_timer(&mut self, asked: Vec<Config>) -> Result<(), Stop> {
        debug!(settings = asked.len(), "no settings reply");
        if asked.len() > 1 {
            self.alone = asked.into();
        } else {
            for config in asked {
                self.unanswered(config);
            }
        }
        self.ask_next_alone().await
    }

    pub(super) fn settings_reply(&mut self, status: u8, values: &[ConfigValue]) {
        let Some(read) = self.read.take() else {
            return;
        };
        if status != 0 {
            let why = ReadError::InvalidValue {
                what: "settings read status",
                raw: u32::from(status),
            };
            self.readings(|x| {
                for config in &read.what {
                    set_error(x, *config, &why);
                }
            });
            return;
        }
        let read_at = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        for config in read.what {
            match values.iter().find(|v| v.id == config.id()) {
                Some(value) => {
                    if !self.read_during_write(value, read_at) {
                        self.apply(value, read_at);
                    }
                }
                None => self.unanswered(config),
            }
        }
    }

    /// A setting asked for and not answered.
    fn unanswered(&self, config: Config) {
        self.readings(|x| match config {
            Config::Gestures => no_reply(&mut x.gestures),
            Config::EqPreset => no_reply(&mut x.eq_preset),
            Config::NoiseControl => {
                no_reply(&mut x.noise_control);
                no_reply(&mut x.noise_level);
            }
            Config::AutoNoise => no_reply(&mut x.auto_noise),
            Config::AutoAnswer => no_reply(&mut x.auto_answer),
            Config::LowLatency => no_reply(&mut x.low_latency),
        });
    }

    /// The level in a report of the noise control mode; nothing in any other.
    pub(super) fn level(&self, value: &ConfigValue, freshness: Freshness, waits: bool) {
        if value.id == Config::NoiseControl.id()
            && let Some(model) = self.model
        {
            self.readings(|x| x.level_said(model, &value.value, freshness, waits));
        }
    }

    /// What the earbuds said about a setting the model reads; anything else is ignored.
    pub(super) fn apply(&self, value: &ConfigValue, freshness: Freshness) {
        let Some(config) = Config::from_id(value.id) else {
            return;
        };
        if !self.reads(config) {
            return;
        }
        self.level(value, freshness, false);
        self.readings(|x| match parse(config, &value.value) {
            Ok(Parsed::EqPreset(p)) => observe(&mut x.eq_preset, p, freshness),
            Ok(Parsed::LowLatency(on)) => observe(&mut x.low_latency, on, freshness),
            Ok(Parsed::AutoNoise(on)) => observe(&mut x.auto_noise, on, freshness),
            Ok(Parsed::AutoAnswer(on)) => observe(&mut x.auto_answer, on, freshness),
            Ok(Parsed::Gestures(g)) => observe(&mut x.gestures, g, freshness),
            Ok(Parsed::NoiseControl(mode, _)) => observe(&mut x.noise_control, mode, freshness),
            Err(why) => set_error(x, config, &why),
        });
    }

    /// Whether this link's model reads `config`.
    fn reads(&self, config: Config) -> bool {
        self.model.is_some_and(|m| match config {
            Config::Gestures => m.caps.gestures,
            Config::EqPreset => !m.caps.eq_presets.is_empty(),
            Config::NoiseControl => m.caps.noise_control,
            Config::AutoNoise => m.auto_noise(),
            Config::AutoAnswer => m.auto_answer(),
            Config::LowLatency => m.caps.low_latency,
        })
    }
}
