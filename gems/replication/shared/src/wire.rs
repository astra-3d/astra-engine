//! Numbers on the wire, and places.
//!
//! Everything that reads takes bytes that anyone may have sent: it returns an error, and
//! never panics or sets aside memory that the bytes only claim to need.

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

/// The bytes make no sense.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Damaged;

pub type Read<T> = Result<T, Damaged>;

/// Bytes that have not been read yet.
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    pub fn bytes<const N: usize>(&mut self) -> Read<[u8; N]> {
        let (first, rest) = self.0.split_first_chunk().ok_or(Damaged)?;
        self.0 = rest;
        Ok(*first)
    }

    pub fn byte(&mut self) -> Read<u8> {
        self.bytes::<1>().map(|[byte]| byte)
    }

    /// A number that takes fewer bytes the smaller it is.
    pub fn number(&mut self) -> Read<u64> {
        let mut number = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            let part = u64::from(byte & 0x7F);
            if shift == 63 && part > 1 {
                return Err(Damaged);
            }
            number |= part << shift;
            if byte < 0x80 {
                return Ok(number);
            }
        }
        Err(Damaged)
    }

    pub fn small(&mut self) -> Read<u32> {
        self.number()?.try_into().map_err(|_| Damaged)
    }

    /// Reads one value as serde does, and leaves what follows.
    pub fn value<T: serde::de::DeserializeOwned>(&mut self) -> Read<T> {
        let (value, rest) = postcard::take_from_bytes(self.0).map_err(|_| Damaged)?;
        self.0 = rest;
        Ok(value)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

pub fn write_number(bytes: &mut Vec<u8>, mut number: u64) {
    while number >= 0x80 {
        bytes.push(number as u8 | 0x80);
        number >>= 7;
    }
    bytes.push(number as u8);
}

/// Small numbers on both sides of 0 become small numbers.
fn fold(number: i32) -> u64 {
    ((number << 1) ^ (number >> 31)) as u32 as u64
}

fn unfold(number: u32) -> i32 {
    (number >> 1) as i32 ^ -((number & 1) as i32)
}

/// Heights go to 131 km up and down.
const HEIGHT_STEP: f32 = 1.0 / 64.0;

const IS_TURNED: u8 = 1;
const IS_UPRIGHT: u8 = 2;
const IS_SCALED: u8 = 4;

/// The largest value of the three smallest parts of a rotation.
const SMALL: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Writes a place in 9 to 25 bytes, close to the origin: 8 mm sideways and in height, and a
/// third of a degree.
pub fn write_place(bytes: &mut Vec<u8>, sector: Sector, transform: &Transform) {
    write_number(bytes, fold(sector.x));
    write_number(bytes, fold(sector.z));
    let Transform {
        translation,
        rotation,
        scale,
    } = *transform;
    let side = |v: f32| ((v / SECTOR_SIZE + 0.5) * 65_535.0).round() as u16;
    bytes.extend(side(translation.x).to_le_bytes());
    bytes.extend(side(translation.z).to_le_bytes());
    let height = (translation.y / HEIGHT_STEP).round() as i32;
    let height = height.clamp(-(1 << 23), (1 << 23) - 1);
    bytes.extend(&height.to_le_bytes()[..3]);

    let is_turned = rotation != Quat::IDENTITY && rotation.is_finite();
    let is_upright = rotation.x.abs() < 1e-4 && rotation.z.abs() < 1e-4;
    let is_scaled = scale != Vec3::ONE;
    bytes.push(
        (u8::from(is_turned) * IS_TURNED)
            | (u8::from(is_upright) * IS_UPRIGHT)
            | (u8::from(is_scaled) * IS_SCALED),
    );
    if is_turned && is_upright {
        let turn = 2.0 * rotation.y.atan2(rotation.w) / std::f32::consts::TAU;
        let turn = (turn.rem_euclid(1.0) * 65_536.0).round() as u32 as u16;
        bytes.extend(turn.to_le_bytes());
    } else if is_turned {
        let parts = rotation.normalize().to_array();
        let largest = (0..4).max_by(|&a, &b| parts[a].abs().total_cmp(&parts[b].abs()));
        let largest = largest.expect("there are four");
        let sign = parts[largest].signum();
        let mut packed = largest as u32;
        for (_, part) in parts.iter().enumerate().filter(|(i, _)| *i != largest) {
            let part = (part * sign / SMALL + 1.0) / 2.0 * 1023.0;
            packed = packed << 10 | (part.round() as u32).min(1023);
        }
        bytes.extend(packed.to_le_bytes());
    }
    if is_scaled {
        bytes.extend(scale.to_array().iter().flat_map(|v| v.to_le_bytes()));
    }
}

pub fn read_place(from: &mut Reader) -> Read<(Sector, Transform)> {
    let sector = Sector::new(unfold(from.small()?), unfold(from.small()?));
    let side = |bytes| (f32::from(u16::from_le_bytes(bytes)) / 65_535.0 - 0.5) * SECTOR_SIZE;
    let (x, z) = (side(from.bytes()?), side(from.bytes()?));
    let [a, b, c] = from.bytes()?;
    let height = i32::from_le_bytes([0, a, b, c]) >> 8;
    let flags = from.byte()?;
    if flags & !(IS_TURNED | IS_UPRIGHT | IS_SCALED) != 0 {
        return Err(Damaged);
    }
    let rotation = if flags & IS_TURNED == 0 {
        Quat::IDENTITY
    } else if flags & IS_UPRIGHT != 0 {
        let turn = f32::from(u16::from_le_bytes(from.bytes()?)) / 65_536.0;
        Quat::from_rotation_y(turn * std::f32::consts::TAU)
    } else {
        let packed = u32::from_le_bytes(from.bytes()?);
        let largest = (packed >> 30) as usize;
        let mut parts = [0.0; 4];
        let mut shift = 30;
        for (_, part) in parts.iter_mut().enumerate().filter(|(i, _)| *i != largest) {
            shift -= 10;
            *part = ((packed >> shift & 1023) as f32 / 1023.0 * 2.0 - 1.0) * SMALL;
        }
        let rest = 1.0 - parts.iter().map(|part| part * part).sum::<f32>();
        parts[largest] = rest.max(0.0).sqrt();
        Quat::from_array(parts).normalize()
    };
    let mut scale = Vec3::ONE;
    if flags & IS_SCALED != 0 {
        for part in [&mut scale.x, &mut scale.y, &mut scale.z] {
            *part = f32::from_le_bytes(from.bytes()?);
        }
        if !scale.is_finite() {
            return Err(Damaged);
        }
    }
    let transform = Transform {
        translation: Vec3::new(x, height as f32 * HEIGHT_STEP, z),
        rotation,
        scale,
    };
    Ok((sector, transform))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_come_back_and_are_short_when_small() {
        for number in [0, 1, 127, 128, 300, u64::from(u32::MAX), u64::MAX] {
            let mut bytes = Vec::new();
            write_number(&mut bytes, number);
            assert_eq!(
                bytes.len(),
                (64 - number.leading_zeros()).max(1).div_ceil(7) as usize
            );
            assert_eq!(Reader(&bytes).number(), Ok(number));
            assert_eq!(Reader(&bytes[..bytes.len() - 1]).number(), Err(Damaged));
        }
        assert_eq!(Reader(&[0xFF; 20]).number(), Err(Damaged));
        for number in [0, -1, 1, i32::MIN, i32::MAX] {
            assert_eq!(unfold(fold(number) as u32), number);
        }
    }

    #[test]
    fn places_come_back_nearly_the_same() {
        let turns = [
            Quat::IDENTITY,
            Quat::from_rotation_y(3.0),
            Quat::from_rotation_y(-1.0),
            Quat::from_euler(astra_engine::math::EulerRot::XYZ, 1.0, -2.0, 0.5),
            Quat::from_rotation_x(3.1),
        ];
        for (i, rotation) in turns.into_iter().enumerate() {
            let sector = [Sector::ORIGIN, Sector::new(976_563, -976_563)][i % 2];
            let transform = Transform {
                translation: Vec3::new(-512.0 + i as f32 * 256.0, 77.77 * i as f32 - 90.0, 512.0),
                rotation,
                scale: if i < 3 {
                    Vec3::ONE
                } else {
                    Vec3::new(1.0, 2.5, 1.0)
                },
            };
            let mut bytes = Vec::new();
            write_place(&mut bytes, sector, &transform);
            let mut reader = Reader(&bytes);
            let (back_sector, back) = read_place(&mut reader).unwrap();
            assert!(reader.is_empty());
            assert_eq!((back_sector, back.scale), (sector, transform.scale));
            assert!(
                (back.translation - transform.translation)
                    .abs()
                    .max_element()
                    < 0.009
            );
            assert!(
                back.rotation.angle_between(rotation) < 0.006,
                "{rotation} {}",
                back.rotation
            );
            for end in 0..bytes.len() {
                assert!(read_place(&mut Reader(&bytes[..end])).is_err());
            }
        }
    }
}
