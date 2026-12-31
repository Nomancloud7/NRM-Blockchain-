#![forbid(unsafe_code)]

//! Experimental TCP framing and peer handshake for Black Chain.
//! This crate is not authenticated, consensus-capable, or production-ready.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const MAGIC: &[u8; 4] = b"BCHN";
pub const PROTOCOL_VERSION: u16 = 1;
pub const MAX_FRAME_BYTES: usize = 1_048_576;
const HELLO_TAG: u8 = 0;
const PING_TAG: u8 = 1;
const PONG_TAG: u8 = 2;
const STATUS_TAG: u8 = 3;
const BLOCK_ANNOUNCE_TAG: u8 = 4;
const GET_BLOCK_TAG: u8 = 5;
const BLOCK_DATA_TAG: u8 = 6;
const BLOCK_DATA_HEADER_BYTES: usize = 1 + 32 + 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NetworkConfig {
    pub chain_id: [u8; 32],
    pub protocol_version: u16,
    pub timeout: Duration,
}

impl NetworkConfig {
    pub fn new(chain_id: [u8; 32], timeout: Duration) -> Self {
        Self {
            chain_id,
            protocol_version: PROTOCOL_VERSION,
            timeout,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Message {
    Ping {
        nonce: u64,
    },
    Pong {
        nonce: u64,
    },
    Status {
        height: u64,
        tip_hash: [u8; 32],
    },
    BlockAnnounce {
        height: u64,
        block_hash: [u8; 32],
    },
    GetBlock {
        block_hash: [u8; 32],
    },
    /// Opaque bounded block bytes. The receiving chain must decode and validate them.
    BlockData {
        block_hash: [u8; 32],
        data: Vec<u8>,
    },
}

#[derive(Debug)]
pub enum NetworkError {
    Io(io::Error),
    InvalidFrame(&'static str),
    UnsupportedVersion { expected: u16, received: u16 },
    WrongChain,
}

impl std::fmt::Display for NetworkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "network I/O error: {error}"),
            Self::InvalidFrame(reason) => write!(f, "invalid network frame: {reason}"),
            Self::UnsupportedVersion { expected, received } => write!(
                f,
                "protocol version mismatch: expected {expected}, received {received}"
            ),
            Self::WrongChain => write!(f, "peer belongs to a different chain"),
        }
    }
}

impl std::error::Error for NetworkError {}
impl From<io::Error> for NetworkError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

/// Connect and complete the initial chain/version handshake before returning the stream.
pub fn connect_peer(address: SocketAddr, config: NetworkConfig) -> Result<TcpStream, NetworkError> {
    let stream = TcpStream::connect_timeout(&address, config.timeout)?;
    stream.set_read_timeout(Some(config.timeout))?;
    stream.set_write_timeout(Some(config.timeout))?;
    perform_handshake(&stream, config)?;
    Ok(stream)
}

/// Complete the same handshake on an already accepted TCP stream.
pub fn accept_peer(stream: TcpStream, config: NetworkConfig) -> Result<TcpStream, NetworkError> {
    stream.set_read_timeout(Some(config.timeout))?;
    stream.set_write_timeout(Some(config.timeout))?;
    perform_handshake(&stream, config)?;
    Ok(stream)
}

fn perform_handshake(stream: &TcpStream, config: NetworkConfig) -> Result<(), NetworkError> {
    let mut hello = Vec::with_capacity(39);
    hello.push(HELLO_TAG);
    hello.extend_from_slice(MAGIC);
    hello.extend_from_slice(&config.protocol_version.to_be_bytes());
    hello.extend_from_slice(&config.chain_id);
    write_frame(&mut &*stream, &hello)?;

    let peer = read_frame(&mut &*stream)?;
    if peer.len() != 39 || peer[0] != HELLO_TAG || &peer[1..5] != MAGIC {
        return Err(NetworkError::InvalidFrame("invalid handshake"));
    }
    let received = u16::from_be_bytes([peer[5], peer[6]]);
    if received != config.protocol_version {
        return Err(NetworkError::UnsupportedVersion {
            expected: config.protocol_version,
            received,
        });
    }
    if peer[7..39] != config.chain_id {
        return Err(NetworkError::WrongChain);
    }
    Ok(())
}

pub fn send_message<W: Write>(writer: &mut W, message: &Message) -> Result<(), NetworkError> {
    let mut payload = Vec::with_capacity(41);
    match message {
        Message::Ping { nonce } => {
            payload.push(PING_TAG);
            payload.extend_from_slice(&nonce.to_be_bytes());
        }
        Message::Pong { nonce } => {
            payload.push(PONG_TAG);
            payload.extend_from_slice(&nonce.to_be_bytes());
        }
        Message::Status { height, tip_hash } => {
            payload.push(STATUS_TAG);
            payload.extend_from_slice(&height.to_be_bytes());
            payload.extend_from_slice(tip_hash);
        }
        Message::BlockAnnounce {
            height,
            block_hash,
        } => {
            payload.push(BLOCK_ANNOUNCE_TAG);
            payload.extend_from_slice(&height.to_be_bytes());
            payload.extend_from_slice(block_hash);
        }
        Message::GetBlock { block_hash } => {
            payload.push(GET_BLOCK_TAG);
            payload.extend_from_slice(block_hash);
        }
        Message::BlockData { block_hash, data } => {
            if data.is_empty() || data.len() > MAX_FRAME_BYTES - BLOCK_DATA_HEADER_BYTES {
                return Err(NetworkError::InvalidFrame(
                    "block payload is outside permitted bounds",
                ));
            }
            payload.push(BLOCK_DATA_TAG);
            payload.extend_from_slice(block_hash);
            payload.extend_from_slice(&(data.len() as u32).to_be_bytes());
            payload.extend_from_slice(data);
        }
    }
    write_frame(writer, &payload)
}

pub fn receive_message<R: Read>(reader: &mut R) -> Result<Message, NetworkError> {
    let payload = read_frame(reader)?;
    match payload.first().copied() {
        Some(PING_TAG) if payload.len() == 9 => Ok(Message::Ping {
            nonce: read_u64(&payload[1..9]),
        }),
        Some(PONG_TAG) if payload.len() == 9 => Ok(Message::Pong {
            nonce: read_u64(&payload[1..9]),
        }),
        Some(STATUS_TAG) if payload.len() == 41 => {
            let mut tip_hash = [0u8; 32];
            tip_hash.copy_from_slice(&payload[9..41]);
            Ok(Message::Status {
                height: read_u64(&payload[1..9]),
                tip_hash,
            })
        }
        Some(BLOCK_ANNOUNCE_TAG) if payload.len() == 41 => {
            let mut block_hash = [0u8; 32];
            block_hash.copy_from_slice(&payload[9..41]);
            Ok(Message::BlockAnnounce {
                height: read_u64(&payload[1..9]),
                block_hash,
            })
        }
        Some(GET_BLOCK_TAG) if payload.len() == 33 => {
            let mut block_hash = [0u8; 32];
            block_hash.copy_from_slice(&payload[1..33]);
            Ok(Message::GetBlock { block_hash })
        }
        Some(BLOCK_DATA_TAG) if payload.len() >= BLOCK_DATA_HEADER_BYTES => {
            let mut block_hash = [0u8; 32];
            block_hash.copy_from_slice(&payload[1..33]);
            let data_len = u32::from_be_bytes(
                payload[33..37].try_into().expect("four-byte length"),
            ) as usize;
            if data_len == 0 || data_len != payload.len() - BLOCK_DATA_HEADER_BYTES {
                return Err(NetworkError::InvalidFrame(
                    "block payload length mismatch",
                ));
            }
            Ok(Message::BlockData {
                block_hash,
                data: payload[BLOCK_DATA_HEADER_BYTES..].to_vec(),
            })
        }
        _ => Err(NetworkError::InvalidFrame(
            "unknown message tag or invalid message length",
        )),
    }
}

fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> Result<(), NetworkError> {
    if payload.is_empty() || payload.len() > MAX_FRAME_BYTES {
        return Err(NetworkError::InvalidFrame(
            "frame length is outside permitted bounds",
        ));
    }
    writer.write_all(&(payload.len() as u32).to_be_bytes())?;
    writer.write_all(payload)?;
    writer.flush()?;
    Ok(())
}

fn read_frame<R: Read>(reader: &mut R) -> Result<Vec<u8>, NetworkError> {
    let mut length = [0u8; 4];
    reader.read_exact(&mut length)?;
    let length = u32::from_be_bytes(length) as usize;
    if length == 0 || length > MAX_FRAME_BYTES {
        return Err(NetworkError::InvalidFrame(
            "frame length is outside permitted bounds",
        ));
    }
    let mut payload = vec![0u8; length];
    reader.read_exact(&mut payload)?;
    Ok(payload)
}

fn read_u64(bytes: &[u8]) -> u64 {
    u64::from_be_bytes(bytes.try_into().expect("validated eight-byte slice"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_ping_pong_and_status() {
        let messages = [
            Message::Ping { nonce: 42 },
            Message::Pong { nonce: u64::MAX },
            Message::Status {
                height: 7,
                tip_hash: [0xabu8; 32],
            },
            Message::BlockAnnounce {
                height: 8,
                block_hash: [0x11; 32],
            },
            Message::GetBlock {
                block_hash: [0x22; 32],
            },
            Message::BlockData {
                block_hash: [0x33; 32],
                data: vec![0x44; 256],
            },
        ];
        for message in messages {
            let mut bytes = Vec::new();
            send_message(&mut bytes, &message).unwrap();
            assert_eq!(receive_message(&mut bytes.as_slice()).unwrap(), message);
        }
    }

    #[test]
    fn rejects_empty_and_oversized_block_payloads() {
        let mut bytes = Vec::new();
        assert!(matches!(
            send_message(
                &mut bytes,
                &Message::BlockData {
                    block_hash: [1; 32],
                    data: vec![],
                }
            ),
            Err(NetworkError::InvalidFrame(_))
        ));
        assert!(matches!(
            send_message(
                &mut bytes,
                &Message::BlockData {
                    block_hash: [1; 32],
                    data: vec![0; MAX_FRAME_BYTES],
                }
            ),
            Err(NetworkError::InvalidFrame(_))
        ));
    }

    #[test]
    fn rejects_zero_and_oversized_frames_before_allocating_payload() {
        for length in [0u32, (MAX_FRAME_BYTES as u32) + 1] {
            let bytes = length.to_be_bytes().to_vec();
            assert!(matches!(
                read_frame(&mut bytes.as_slice()),
                Err(NetworkError::InvalidFrame(_))
            ));
        }
    }

    #[test]
    fn rejects_unknown_tags_and_wrong_lengths() {
        let payload = [99u8, 0, 0];
        let mut bytes = (payload.len() as u32).to_be_bytes().to_vec();
        bytes.extend_from_slice(&payload);
        assert!(matches!(
            receive_message(&mut bytes.as_slice()),
            Err(NetworkError::InvalidFrame(_))
        ));
    }

    #[test]
    fn loopback_handshake_accepts_matching_chain_and_version() {
        use std::net::TcpListener;
        use std::thread;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let config = NetworkConfig::new([7u8; 32], Duration::from_secs(2));
        let server_config = config;
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            accept_peer(stream, server_config).unwrap()
        });
        let client = connect_peer(address, config).unwrap();
        let server_stream = server.join().unwrap();
        assert!(client.peer_addr().is_ok());
        assert!(server_stream.peer_addr().is_ok());
    }

    #[test]
    fn loopback_handshake_rejects_wrong_chain() {
        use std::net::TcpListener;
        use std::thread;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server_config = NetworkConfig::new([1u8; 32], Duration::from_secs(2));
        let client_config = NetworkConfig::new([2u8; 32], Duration::from_secs(2));
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            accept_peer(stream, server_config)
        });
        let client_result = connect_peer(address, client_config);
        let server_result = server.join().unwrap();
        assert!(matches!(client_result, Err(NetworkError::WrongChain)));
        assert!(matches!(server_result, Err(NetworkError::WrongChain)));
    }
}
