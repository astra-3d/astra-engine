//! What is on the stream: a greeting, then messages with their length before them.

use std::io::{Error, ErrorKind, Result};

use bytes::Bytes;
use quinn::{RecvStream, SendStream};

use crate::{PlayerId, Protocol};

/// Changes when this file does.
const MAGIC: [u8; 8] = *b"AE-NET\x02\0";

/// Tokens are not longer than this.
pub const MAX_TOKEN: usize = 4096;

/// The longest text that says why a client is refused.
const MAX_REASON: usize = 512;

fn bad(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what)
}

pub async fn read(stream: &mut RecvStream, limit: usize) -> Result<Bytes> {
    let mut size = [0; 4];
    stream.read_exact(&mut size).await.map_err(Error::other)?;
    let size = u32::from_le_bytes(size) as usize;
    // Before any memory is set aside for it.
    if size > limit {
        return Err(bad("a message is too large"));
    }
    let mut bytes = vec![0; size];
    stream.read_exact(&mut bytes).await.map_err(Error::other)?;
    Ok(bytes.into())
}

pub async fn write(stream: &mut SendStream, message: Bytes) -> Result<()> {
    let size = (message.len() as u32).to_le_bytes();
    stream.write_all(&size).await?;
    stream.write_chunk(message).await?;
    Ok(())
}

pub struct Hello {
    pub protocol: Protocol,
    pub token: Vec<u8>,
}

impl Hello {
    pub fn encode(&self) -> Bytes {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(self.protocol.version.to_le_bytes());
        bytes.extend(self.protocol.types.to_le_bytes());
        bytes.extend(&self.token);
        bytes.into()
    }

    pub async fn read(stream: &mut RecvStream) -> Result<Self> {
        Self::decode(&read(stream, MAX_TOKEN + 20).await?)
    }

    fn decode(bytes: &[u8]) -> Result<Self> {
        let rest = bytes.strip_prefix(&MAGIC);
        let rest = rest.ok_or_else(|| bad("this client is made with another engine version"))?;
        let short = || bad("the greeting is cut off");
        let (&version, rest) = rest.split_first_chunk().ok_or_else(short)?;
        let (&types, token) = rest.split_first_chunk().ok_or_else(short)?;
        Ok(Self {
            protocol: Protocol {
                version: u32::from_le_bytes(version),
                types: u64::from_le_bytes(types),
            },
            token: token.to_vec(),
        })
    }
}

/// The answer to a greeting: the player, or why not.
pub type Answer = std::result::Result<PlayerId, String>;

pub fn encode_answer(answer: &Answer) -> Bytes {
    match answer {
        Ok(PlayerId(id)) => [&[1], id.to_le_bytes().as_slice()].concat().into(),
        Err(reason) => {
            let end = reason.floor_char_boundary(MAX_REASON);
            [&[0], &reason.as_bytes()[..end]].concat().into()
        }
    }
}

pub async fn read_answer(stream: &mut RecvStream) -> Result<Answer> {
    decode_answer(&read(stream, MAX_REASON + 1).await?)
}

fn decode_answer(bytes: &[u8]) -> Result<Answer> {
    match bytes {
        [1, id @ ..] => {
            let id = id.try_into().map_err(|_| bad("the answer is cut off"))?;
            Ok(Ok(PlayerId(u64::from_le_bytes(id))))
        }
        [0, reason @ ..] => Ok(Err(String::from_utf8_lossy(reason).into_owned())),
        _ => Err(bad("the server gave an unknown answer")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greetings_and_answers_come_back_and_damaged_ones_are_errors() {
        let hello = Hello {
            protocol: Protocol {
                version: 7,
                types: u64::MAX - 3,
            },
            token: b"token".to_vec(),
        };
        let bytes = hello.encode();
        let back = Hello::decode(&bytes).unwrap();
        assert_eq!((back.protocol, back.token), (hello.protocol, hello.token));
        for end in 0..20 {
            assert!(Hello::decode(&bytes[..end]).is_err(), "{end}");
        }
        for answer in [Ok(PlayerId(9)), Err("full".to_owned())] {
            assert_eq!(decode_answer(&encode_answer(&answer)).unwrap(), answer);
        }
        assert!(decode_answer(&[]).is_err() && decode_answer(&[1, 2]).is_err());
        assert!(decode_answer(&[2]).is_err());
        // Cut between characters, not inside of one.
        let long = decode_answer(&encode_answer(&Err("é".repeat(600)))).unwrap();
        assert_eq!(long, Err("é".repeat(MAX_REASON / 2)));
    }
}
