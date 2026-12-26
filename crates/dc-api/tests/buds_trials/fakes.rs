//! Earbuds and headphones that answer: each has one setting, says what it has, and takes a change of it or not.
//!
//! provenance: derived-doc. The layouts are those the session tests of each brand name (`crates/dc-api/src/session/*/tests.rs`,
//! `tests/fixtures`); the P31i's state is a real one (`crates/dc-protocol/src/soundcore/captures/d1202_01.83.txt`). The values and the
//! times are ours.

use std::sync::{Arc, Mutex, MutexGuard};

use dc_protocol::model::{SPP_UUID, Uuid128};
use dc_transport::{
    BoxFuture, BtAddr, Link, LinkProfile, PairedDevice, Transport, TransportError, TransportEvent,
};
use tokio::sync::mpsc;

/// What the device is like, and what it was sent.
pub(crate) struct Buds {
    pub(crate) brand: Brand,
    /// The byte of the setting.
    pub(crate) has: u8,
    /// Whether it takes a change.
    pub(crate) takes: bool,
    /// Whether it says anything.
    pub(crate) silent: bool,
    /// Its firmware, one digit.
    pub(crate) firmware: u8,
    /// Every change of the setting it was sent: the data.
    pub(crate) sent: Vec<Vec<u8>>,
    links: Vec<mpsc::Sender<Vec<u8>>>,
    connected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Brand {
    /// The CMF Buds: noise control.
    Cmf,
    /// The Elite 7 Active: noise mode.
    Jabra,
    /// The P31i: noise control mode.
    Soundcore,
    /// The `FreeBuds` SE 2: equalizer.
    Huawei,
    /// The W200BT Plus: equalizer.
    Edifier,
}

#[derive(Clone)]
pub(crate) struct Fake(Arc<Mutex<Buds>>);

const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 9]);
const NOTHING: Uuid128 = dc_protocol::nothing::models::NOTHING_UUID;

impl Fake {
    pub(crate) fn new(brand: Brand, has: u8) -> Self {
        Self(Arc::new(Mutex::new(Buds {
            brand,
            has,
            takes: true,
            silent: false,
            firmware: 1,
            sent: Vec::new(),
            links: Vec::new(),
            connected: true,
        })))
    }

    pub(crate) fn it(&self) -> MutexGuard<'_, Buds> {
        self.0.lock().unwrap()
    }

    /// Out of reach: the link ends, and no other opens.
    pub(crate) fn go_away(&self) {
        let mut buds = self.it();
        buds.connected = false;
        buds.links.clear();
    }

    pub(crate) fn come_back(&self) {
        self.it().connected = true;
    }
}

fn hex(text: &str) -> Vec<u8> {
    let bytes = text.split_whitespace();
    bytes.map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
}

impl Buds {
    fn name(&self) -> &'static str {
        match self.brand {
            Brand::Cmf => "CMF Buds",
            Brand::Jabra => "Jabra Elite 7 Active",
            Brand::Soundcore => "Pocket Earbuds",
            Brand::Huawei => "HUAWEI FreeBuds SE 2",
            Brand::Edifier => "EDIFIER W200BT Plus",
        }
    }

    fn uuids(&self) -> Vec<Uuid128> {
        match self.brand {
            Brand::Cmf => vec![NOTHING],
            Brand::Jabra | Brand::Huawei => vec![SPP_UUID],
            Brand::Soundcore => {
                // As `d1202.toml:3` of the device simulator has it, in the table of the models.
                let mut all = dc_protocol::soundcore::models::SOUNDCORE_MODELS.iter();
                vec![
                    SPP_UUID,
                    all.find(|m| m.name == "P31i").unwrap().vendor_uuid(),
                ]
            }
            Brand::Edifier => vec![dc_protocol::edifier::models::EDIFIER_UUID],
        }
    }

    fn change(&mut self, data: &[u8], value: u8) {
        self.sent.push(data.to_vec());
        if self.takes {
            self.has = value;
        }
    }

    /// What it says to one frame.
    fn answer(&mut self, frame: &[u8]) -> Vec<Vec<u8>> {
        if self.silent {
            return Vec::new();
        }
        match self.brand {
            Brand::Cmf => self.cmf(frame),
            Brand::Jabra => self.jabra(frame),
            Brand::Soundcore => self.soundcore(frame),
            Brand::Huawei => self.huawei(frame),
            Brand::Edifier => self.edifier(frame),
        }
    }

    fn cmf(&mut self, frame: &[u8]) -> Vec<Vec<u8>> {
        let (kind, sequence) = (u16::from_le_bytes([frame[3], frame[4]]), frame[7]);
        let data = frame[8..frame.len() - 2].to_vec();
        let says = match kind {
            0xC01C => vec![0x68, 0xB1],
            0xC042 => format!("1.0.5.0{}", self.firmware).into_bytes(),
            0xC01E => vec![1, self.has, 0],
            0xF00F => {
                self.change(&data, data[1]);
                Vec::new()
            }
            _ => Vec::new(),
        };
        let [low, high] = (kind & 0x7FFF).to_le_bytes();
        let len = u8::try_from(says.len()).unwrap();
        let mut out = vec![0x55, 0x60, 1, low, high, len, 0, sequence];
        out.extend(says);
        out.extend(dc_protocol::nothing::frame::crc16(&out).to_le_bytes());
        vec![out]
    }

    fn jabra(&mut self, frame: &[u8]) -> Vec<Vec<u8>> {
        let (head, body) = (&frame[..5], &frame[4..]);
        let says = match body {
            [0x02, 0x11] => hex("02 11 e7 24"),
            [0x02, 0x03] => vec![2, 3, 5, b'2', b'.', b'2', b'.', b'0' + self.firmware],
            [0x13, 0xBE, 1] => vec![0x13, 0xBE, self.has],
            [0x13, 0xBE, 1, mode] => {
                self.change(body, *mode);
                [&[0xFF], head].concat()
            }
            _ => return Vec::new(),
        };
        let shape = 0xC0 | u8::try_from(says.len() + 4).unwrap();
        vec![[vec![9, 4, frame[2], shape], says].concat()]
    }

    fn soundcore(&mut self, frame: &[u8]) -> Vec<Vec<u8>> {
        let command = [frame[5], frame[6]];
        let says = match command {
            [1, 1] => {
                let text =
                    include_str!("../../../dc-protocol/src/soundcore/captures/d1202_01.83.txt");
                let state = text.lines().find_map(|l| l.strip_prefix("< 0101 "));
                let mut state = hex(state.unwrap());
                state[119] = self.has;
                // The last digit of both firmware versions.
                (state[10], state[15]) = (b'0' + self.firmware, b'0' + self.firmware);
                state
            }
            [6, 0x81] => {
                let data = frame[9..frame.len() - 1].to_vec();
                self.change(&data, data[0]);
                Vec::new()
            }
            _ => return Vec::new(),
        };
        let len = u16::try_from(says.len() + 10).unwrap().to_le_bytes();
        let mut out = vec![9, 0xFF, 0, 0, 1, command[0], command[1], len[0], len[1]];
        out.extend(says);
        out.push(dc_protocol::soundcore::frame::checksum(&out));
        vec![out]
    }

    fn huawei(&mut self, frame: &[u8]) -> Vec<Vec<u8>> {
        let (command, fields) = ([frame[4], frame[5]], &frame[6..frame.len() - 2]);
        let says = match command {
            [1, 7] => {
                let firmware = format!("5.0.0.{}", self.firmware).into_bytes();
                let number = b"BTFT0021-000147";
                [&[7, 7][..], &firmware, &[10, 15], number].concat()
            }
            [1, 8] => hex("01 01 64 02 03 64 64 59 03 03 00 00 00"),
            [0x2B, 0x4A] => [&[1, 1, 1, 2, 1, self.has][..], &hex("03 04 01 02 03 09")].concat(),
            [0x2B, 0x49] => {
                let fields = fields.to_vec();
                self.change(&fields, fields[2]);
                hex("02 01 00")
            }
            [0x2B, 0x11 | 0x6C] => hex("01 01 00 02 01 00"),
            _ => return Vec::new(),
        };
        let len = u16::try_from(says.len() + 3).unwrap().to_be_bytes();
        let mut out = vec![0x5A, len[0], len[1], 0, command[0], command[1]];
        out.extend(says);
        out.extend(dc_protocol::huawei::frame::crc(&out).to_be_bytes());
        vec![out]
    }

    fn edifier(&mut self, frame: &[u8]) -> Vec<Vec<u8>> {
        let (command, data) = (frame[2], frame[3..frame.len() - 2].to_vec());
        let says = match command {
            0xC6 => vec![3, 0, self.firmware],
            0xD0 => vec![77],
            0xD5 => vec![self.has],
            0xC4 => {
                self.change(&data, data[0]);
                data
            }
            _ => return Vec::new(),
        };
        let mut out = vec![0xBB, u8::try_from(says.len() + 1).unwrap(), command];
        out.extend(says);
        let sum = out.iter().fold(0x2019_u16, |sum, b| sum + u16::from(*b));
        out.extend(sum.to_be_bytes());
        vec![out]
    }
}

impl Transport for Fake {
    fn paired_devices(&self) -> BoxFuture<'_, Result<Vec<PairedDevice>, TransportError>> {
        Box::pin(async move {
            let buds = self.it();
            Ok(vec![PairedDevice {
                addr: ADDR,
                name: Some(buds.name().to_owned()),
                modalias: None,
                uuids: buds.uuids(),
                connected: buds.connected,
                identity_known: true,
            }])
        })
    }

    fn open(&self, _: BtAddr, _: LinkProfile) -> BoxFuture<'_, Result<Link, TransportError>> {
        Box::pin(async move {
            if !self.it().connected {
                return Err(TransportError::NotConnected);
            }
            let (to_app, rx) = mpsc::channel(64);
            let (tx, mut from_app) = mpsc::channel::<Vec<u8>>(64);
            self.it().links.push(to_app.clone());
            let to_app = to_app.downgrade();
            let fake = self.clone();
            tokio::spawn(async move {
                while let Some(frame) = from_app.recv().await {
                    let says = fake.it().answer(&frame);
                    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                    let Some(to_app) = to_app.upgrade() else {
                        return;
                    };
                    for frame in says {
                        let _ = to_app.send(frame).await;
                    }
                }
            });
            Ok(Link { rx, tx })
        })
    }

    fn forget(&self, _: BtAddr) -> BoxFuture<'_, Result<(), TransportError>> {
        Box::pin(async { Err(TransportError::NotPaired) })
    }

    fn events(&self) -> mpsc::Receiver<TransportEvent> {
        let (tx, rx) = mpsc::channel(8);
        // Never ends.
        tokio::spawn(async move {
            tx.closed().await;
        });
        rx
    }
}
