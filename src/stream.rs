use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

pub const BLOCK: usize = 202_752;
pub const LIMIT: usize = 1_048_576;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputMode {
    #[default]
    Still,
    Auto,
    Nvidia,
    Amd,
    Intel,
    Cpu,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub background: Background,
    pub mode: OutputMode,
    pub fps: u32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            background: Background::default(),
            mode: OutputMode::Still,
            fps: 30,
        }
    }
}
impl Options {
    pub fn valid(self) -> bool {
        matches!(self.fps, 15 | 30)
    }
}

#[derive(Serialize, Deserialize, Debug, Default, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Background {
    #[default]
    Theme,
    Aurora,
    Contour,
    Movie,
    Bundle,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Ready {
    pub cached: bool,
    pub name: String,
    pub fps: u32,
}

#[cfg(all(windows, feature = "video-probe"))]
pub type Snapshot = (usize, bool, bool, u64, serde_json::Value, bool, Background);
pub fn read_message(reader: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut size = [0; 4];
    reader.read_exact(&mut size)?;
    let len = u32::from_le_bytes(size) as usize;
    if len > LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "oversize message",
        ));
    }
    let mut msg = vec![0; len];
    reader.read_exact(&mut msg)?;
    Ok(msg)
}
pub fn write_message(writer: &mut impl Write, data: &[u8]) -> io::Result<()> {
    if data.len() > LIMIT {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    writer.write_all(&(data.len() as u32).to_le_bytes())?;
    writer.write_all(data)?;
    writer.flush()
}
pub fn valid_frame(data: &[u8], first: bool) -> bool {
    if data.len() > LIMIT || !(data.starts_with(&[0, 0, 1]) || data.starts_with(&[0, 0, 0, 1])) {
        return false;
    }
    let mut mask = 0u32;
    for s in data.windows(4) {
        if s[..3] == [0, 0, 1] {
            mask |= 1 << (s[3] & 31);
        }
    }
    let key = 1 << 5 | 1 << 7 | 1 << 8;
    if first {
        mask & key == key
    } else {
        mask & (1 << 1 | 1 << 5) != 0
    }
}

#[test]
fn frame_protocol() {
    let key = [0, 0, 0, 1, 103, 0, 0, 1, 104, 0, 0, 1, 101, 12];
    let delta = [0, 0, 1, 65, 56];
    assert!(valid_frame(&key, true));
    assert!(valid_frame(&delta, false));
    assert!(!valid_frame(&delta, true));
    assert!(!valid_frame(&[], false));
    assert!(!valid_frame(&key[..9], true));
    let mut wire = Vec::new();
    for frame in [&key[..], &delta[..], &[]] {
        write_message(&mut wire, frame).unwrap()
    }
    let mut input = wire.as_slice();
    for frame in [&key[..], &delta[..], &[]] {
        assert_eq!(read_message(&mut input).unwrap(), frame)
    }
    assert!(read_message(&mut &[255u8; 4][..]).is_err());
    assert!(read_message(&mut &[10, 0, 0, 0, 1][..]).is_err());
}
