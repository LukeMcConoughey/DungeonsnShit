//! Messages and channels.

use das_sim::{Command, HeroSheet, InputFrame, PlayerId, RunSummary, SimEvent};
use glam::IVec2;
use renet::{ChannelConfig, ConnectionConfig, SendType};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::time::Duration;

/// Bump on any change to a type in this file or in a snapshot.
pub const PROTOCOL_ID: u64 = 0xDA5_0002;
pub const DEFAULT_PORT: u16 = 7777;
/// Ticks between snapshots: 30 a second.
pub const SNAPSHOT_INTERVAL: u32 = 2;
/// Each input is repeated in this many packets, so short bursts of loss are
/// invisible.
pub const INPUT_REDUNDANCY: usize = 12;
pub const MAX_PLAYERS: usize = 4;

/// In order, always arrives.
pub const RELIABLE: u8 = 0;
/// Newest wins.
pub const FAST: u8 = 1;

#[must_use]
pub fn connection_config() -> ConnectionConfig {
    let channels = || {
        vec![
            ChannelConfig {
                channel_id: RELIABLE,
                max_memory_usage_bytes: 2 << 20,
                send_type: SendType::ReliableOrdered { resend_time: Duration::from_millis(120) },
            },
            ChannelConfig {
                channel_id: FAST,
                max_memory_usage_bytes: 4 << 20,
                send_type: SendType::Unreliable,
            },
        ]
    };
    ConnectionConfig {
        available_bytes_per_tick: 60_000,
        server_channels_config: channels(),
        client_channels_config: channels(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClientMessage {
    Hello {
        /// Secret that proves who you are when you reconnect.
        token: u64,
        content: u64,
        archetype: u16,
    },
    Command(Command),
}

/// Sent every tick on the fast channel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputPacket {
    /// Newest snapshot the client holds. The server diffs against it.
    pub have: Option<u32>,
    pub inputs: Vec<InputFrame>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
pub enum Refusal {
    #[error("the server is running different content files")]
    ContentMismatch,
    #[error("the party is full")]
    Full,
    #[error("you joined from somewhere else")]
    Replaced,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome {
        player: PlayerId,
        resumed: bool,
    },
    Refused(Refusal),
    /// Build this floor. `checksum` catches a generator mismatch.
    Floor {
        seed: u64,
        depth: u32,
        checksum: u64,
        broken: Vec<IVec2>,
    },
    Sheet(Box<HeroSheet>),
    Events(Vec<SimEvent>),
    RunOver(RunSummary),
}

#[derive(Debug, thiserror::Error)]
#[error("malformed message: {0}")]
pub struct DecodeError(#[from] bitcode::Error);

pub fn encode<T: Serialize>(value: &T) -> Vec<u8> {
    // Serializing plain owned data to memory has no failure case.
    bitcode::serialize(value).unwrap_or_default()
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, DecodeError> {
    Ok(bitcode::deserialize(bytes)?)
}
