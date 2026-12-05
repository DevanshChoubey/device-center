// Ported from BudsLink (https://github.com/maniacx/BudsLink), googleBuds/googleBudsConfig.js
// (the service and method ids :20-28) and googleBuds/googleBudsProtocol.js (the packet types and
// status :7-18, the packet writer :116-126, the packet reader :128-166), commit
// c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Maestro RPC packet carried inside one HDLC frame.

use super::proto::{
    ProtoError, fields, find_bytes, find_fixed32, find_varint, put_bytes, put_fixed32, put_varint,
};

/// The Maestro service id.
pub const MAESTRO_SERVICE: u32 = 0x7ede_71ea;

/// A Maestro method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// `GetSoftwareInfo`.
    GetSoftwareInfo,
    /// `SubscribeRuntimeInfo`.
    SubscribeRuntimeInfo,
    /// `SubscribeSettingsChanges`.
    SubscribeSettingsChanges,
    /// `WriteSetting`.
    WriteSetting,
    /// `ReadSetting`.
    ReadSetting,
    /// A method id this app does not know.
    Unknown(u32),
}

impl Method {
    /// The method id on the wire.
    #[must_use]
    pub fn id(self) -> u32 {
        match self {
            Self::GetSoftwareInfo => 0x7199_fa44,
            Self::SubscribeRuntimeInfo => 0xe61e_8290,
            Self::SubscribeSettingsChanges => 0x2821_adf5,
            Self::WriteSetting => 0x9e8c_9a1d,
            Self::ReadSetting => 0xaed0_ae51,
            Self::Unknown(id) => id,
        }
    }

    /// The method for a wire id.
    #[must_use]
    pub fn from_id(id: u32) -> Self {
        match id {
            0x7199_fa44 => Self::GetSoftwareInfo,
            0xe61e_8290 => Self::SubscribeRuntimeInfo,
            0x2821_adf5 => Self::SubscribeSettingsChanges,
            0x9e8c_9a1d => Self::WriteSetting,
            0xaed0_ae51 => Self::ReadSetting,
            other => Self::Unknown(other),
        }
    }
}

/// The packet type (field 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketType {
    /// 0.
    Request,
    /// 1.
    Response,
    /// 4.
    ClientError,
    /// 5.
    ServerError,
    /// 7.
    ServerStream,
    /// Any other value.
    Unknown(u64),
}

impl PacketType {
    fn value(self) -> u64 {
        match self {
            Self::Request => 0,
            Self::Response => 1,
            Self::ClientError => 4,
            Self::ServerError => 5,
            Self::ServerStream => 7,
            Self::Unknown(v) => v,
        }
    }

    fn from_value(value: u64) -> Self {
        match value {
            0 => Self::Request,
            1 => Self::Response,
            4 => Self::ClientError,
            5 => Self::ServerError,
            7 => Self::ServerStream,
            other => Self::Unknown(other),
        }
    }
}

/// The packet status (field 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// 0.
    Ok,
    /// 9.
    FailedPrecondition,
    /// Any other value.
    Other(u64),
}

impl Status {
    fn value(self) -> u64 {
        match self {
            Self::Ok => 0,
            Self::FailedPrecondition => 9,
            Self::Other(v) => v,
        }
    }

    fn from_value(value: u64) -> Self {
        match value {
            0 => Self::Ok,
            9 => Self::FailedPrecondition,
            other => Self::Other(other),
        }
    }
}

/// One RPC packet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcPacket {
    /// The packet type.
    pub kind: PacketType,
    /// The channel id.
    pub channel: u32,
    /// The service id.
    pub service: u32,
    /// The method.
    pub method: Method,
    /// The payload bytes (a nested protobuf message).
    pub payload: Vec<u8>,
    /// The status.
    pub status: Status,
    /// The call id.
    pub call_id: u32,
}

/// Why a packet could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RpcError {
    /// The protobuf was malformed.
    #[error(transparent)]
    Proto(#[from] ProtoError),
    /// A field did not fit 32 bits.
    #[error("rpc field {field} is out of range")]
    OutOfRange {
        /// The field's name.
        field: &'static str,
    },
}

/// Narrows a 64-bit protobuf value to a 32-bit one for a named field.
fn narrow(value: u64, field: &'static str) -> Result<u32, RpcError> {
    u32::try_from(value).map_err(|_| RpcError::OutOfRange { field })
}

/// The 32-bit field value for a wire value that upstream truncates (`>>> 0`).
fn low32(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Encodes a packet: fields 1 to 7 in order, each written even when zero.
#[must_use]
pub(super) fn assemble(packet: &RpcPacket) -> Vec<u8> {
    let mut out = Vec::with_capacity(packet.payload.len().saturating_add(24));
    put_varint(&mut out, 1, low32(packet.kind.value()));
    put_varint(&mut out, 2, packet.channel);
    put_fixed32(&mut out, 3, packet.service.to_le_bytes());
    put_fixed32(&mut out, 4, packet.method.id().to_le_bytes());
    put_bytes(&mut out, 5, &packet.payload);
    put_varint(&mut out, 6, low32(packet.status.value()));
    put_varint(&mut out, 7, packet.call_id);
    out
}

/// Decodes a packet. An absent field is zero or empty, as in protobuf.
///
/// # Errors
/// [`RpcError`] for malformed protobuf or a channel or call id above 32 bits.
pub fn decode(bytes: &[u8]) -> Result<RpcPacket, RpcError> {
    let all = fields(bytes)?;
    Ok(RpcPacket {
        kind: PacketType::from_value(find_varint(&all, 1).unwrap_or(0)),
        channel: narrow(find_varint(&all, 2).unwrap_or(0), "channel")?,
        service: find_fixed32(&all, 3).map_or(0, u32::from_le_bytes),
        method: Method::from_id(find_fixed32(&all, 4).map_or(0, u32::from_le_bytes)),
        payload: find_bytes(&all, 5).unwrap_or_default().to_vec(),
        status: Status::from_value(find_varint(&all, 6).unwrap_or(0)),
        call_id: narrow(find_varint(&all, 7).unwrap_or(0), "call id")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn encodes_subscribe_runtime_info_packet() {
        // derived-upstream: googleBudsProtocol.js:116-126 and googleBudsSocket.js:222-232,
        // computed from the algorithm by an independent script.
        let packet = RpcPacket {
            kind: PacketType::Request,
            channel: 18,
            service: MAESTRO_SERVICE,
            method: Method::SubscribeRuntimeInfo,
            payload: Vec::new(),
            status: Status::Ok,
            call_id: 1,
        };
        assert_eq!(
            assemble(&packet),
            [
                0x08, 0x00, 0x10, 0x12, 0x1d, 0xea, 0x71, 0xde, 0x7e, 0x25, 0x90, 0x82, 0x1e, 0xe6,
                0x2a, 0x00, 0x30, 0x00, 0x38, 0x01
            ]
        );
    }

    #[test]
    fn decodes_software_info_packet() {
        // derived-upstream: googleBudsProtocol.js:128-166; the `in sw-info` frame body from the
        // independent script, versions "1.2.300".
        let bytes = [
            0x08, 0x01, 0x10, 0x12, 0x1d, 0xea, 0x71, 0xde, 0x7e, 0x25, 0x44, 0xfa, 0x99, 0x71,
            0x2a, 0x21, 0x0a, 0x09, 0x0a, 0x07, 0x31, 0x2e, 0x32, 0x2e, 0x33, 0x30, 0x30, 0x12,
            0x09, 0x0a, 0x07, 0x31, 0x2e, 0x32, 0x2e, 0x33, 0x30, 0x30, 0x1a, 0x09, 0x0a, 0x07,
            0x31, 0x2e, 0x32, 0x2e, 0x33, 0x30, 0x30, 0x30, 0x00, 0x38, 0xff, 0xff, 0xff, 0xff,
            0x0f,
        ];
        let packet = decode(&bytes).expect("decodes");
        assert_eq!(packet.kind, PacketType::Response);
        assert_eq!(packet.channel, 18);
        assert_eq!(packet.service, MAESTRO_SERVICE);
        assert_eq!(packet.method, Method::GetSoftwareInfo);
        assert_eq!(packet.call_id, 0xffff_ffff);
        assert_eq!(packet.status, Status::Ok);
        assert_eq!(packet.payload.len(), 33);
    }

    #[test]
    fn call_id_above_u32_is_out_of_range() {
        // derived-doc: protobuf varints are 64-bit; our call id is 32-bit.
        let bytes = [0x38, 0x80, 0x80, 0x80, 0x80, 0x10];
        assert_eq!(
            decode(&bytes),
            Err(RpcError::OutOfRange { field: "call id" })
        );
        let bytes = [0x10, 0x80, 0x80, 0x80, 0x80, 0x10];
        assert_eq!(
            decode(&bytes),
            Err(RpcError::OutOfRange { field: "channel" })
        );
    }

    #[test]
    fn empty_packet_is_all_zero() {
        let packet = decode(&[]).expect("decodes");
        assert_eq!(packet.kind, PacketType::Request);
        assert_eq!(packet.method, Method::Unknown(0));
        assert_eq!(packet.payload.len(), 0);
    }

    #[test]
    fn method_ids_round_trip() {
        for method in [
            Method::GetSoftwareInfo,
            Method::SubscribeRuntimeInfo,
            Method::SubscribeSettingsChanges,
            Method::WriteSetting,
            Method::ReadSetting,
            Method::Unknown(0x1234_5678),
        ] {
            assert_eq!(Method::from_id(method.id()), method);
        }
    }

    fn any_packet() -> impl Strategy<Value = RpcPacket> {
        (
            prop::sample::select(vec![
                PacketType::Request,
                PacketType::Response,
                PacketType::ClientError,
                PacketType::ServerError,
                PacketType::ServerStream,
            ]),
            any::<u32>(),
            any::<u32>(),
            prop::sample::select(vec![
                Method::GetSoftwareInfo,
                Method::SubscribeRuntimeInfo,
                Method::SubscribeSettingsChanges,
                Method::WriteSetting,
                Method::ReadSetting,
            ]),
            prop::collection::vec(any::<u8>(), 0..64),
            prop::sample::select(vec![Status::Ok, Status::FailedPrecondition]),
            any::<u32>(),
        )
            .prop_map(
                |(kind, channel, service, method, payload, status, call_id)| RpcPacket {
                    kind,
                    channel,
                    service,
                    method,
                    payload,
                    status,
                    call_id,
                },
            )
    }

    proptest! {
        #[test]
        fn rpc_round_trips(packet in any_packet()) {
            prop_assert_eq!(decode(&assemble(&packet)), Ok(packet));
        }

        #[test]
        fn decode_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..256)) {
            let _ = decode(&bytes);
        }
    }
}
