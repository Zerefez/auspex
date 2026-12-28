//! Reads the values HWiNFO shares with other programs.

#[derive(Debug, PartialEq)]
pub struct Reading {
    pub sensor: String,
    pub label: String,
    pub unit: String,
    pub value: f64,
}

const TEXT: usize = 128;
const UNIT: usize = 16;

/// Bounds-checked access to the shared block.
struct Block<'a>(&'a [u8]);

impl Block<'_> {
    fn bytes(&self, at: usize, length: usize) -> Result<&[u8], String> {
        let end = at.checked_add(length);
        end.and_then(|end| self.0.get(at..end)).ok_or_else(|| "HWiNFO's shared data is cut short".into())
    }

    fn number(&self, at: usize) -> Result<usize, String> {
        Ok(u32::from_le_bytes(self.bytes(at, 4)?.try_into().unwrap()) as usize)
    }

    fn decimal(&self, at: usize) -> Result<f64, String> {
        Ok(f64::from_le_bytes(self.bytes(at, 8)?.try_into().unwrap()))
    }

    fn text(&self, at: usize, length: usize) -> Result<String, String> {
        let bytes = self.bytes(at, length)?.split(|&b| b == 0).next().unwrap_or_default();
        Ok(decode(bytes))
    }

    /// (start, size of one entry, number of entries)
    fn table(&self, at: usize) -> Result<(usize, usize, usize), String> {
        Ok((self.number(at)?, self.number(at + 4)?, self.number(at + 8)?))
    }
}

/// Windows' own setting decides whether HWiNFO writes UTF-8 or, as assumed otherwise, Latin-1.
fn decode(bytes: &[u8]) -> String {
    std::str::from_utf8(bytes).map_or_else(|_| bytes.iter().map(|&b| b as char).collect(), String::from)
}

pub fn parse(memory: &[u8]) -> Result<Vec<Reading>, String> {
    let block = Block(memory);
    if block.bytes(0, 4)? != b"HWiS" {
        return Err("HWiNFO is not sharing its readings".into());
    }
    let (sensors, readings) = (block.table(20)?, block.table(32)?);
    if sensors.1 < 264 || readings.1 < 316 || readings.2 > 65_536 {
        return Err("HWiNFO's shared data has an unknown layout".into());
    }
    (0..readings.2)
        .map(|i| {
            let at = readings.0 + i * readings.1;
            let sensor = sensors.0 + block.number(at + 4)?.min(sensors.2) * sensors.1;
            Ok(Reading {
                sensor: block.text(sensor + 8, TEXT)?,
                label: block.text(at + 12, TEXT)?,
                unit: block.text(at + 268, UNIT)?,
                value: block.decimal(at + 284)?,
            })
        })
        .collect()
}

#[cfg(windows)]
pub fn read() -> Result<Vec<Reading>, String> {
    parse(&copy_shared_memory()?)
}

/// Gives HWiNFO half a minute to start sharing.
#[cfg(windows)]
pub fn wait_until_shared() -> Result<(), String> {
    const TRIES: usize = 30;
    if let Err(why) = read() {
        println!("{why}.\nOpen HWiNFO and turn on Shared Memory Support. If it is on, restart HWiNFO.");
    }
    let shared = (0..TRIES).any(|_| {
        read().is_ok() || {
            std::thread::sleep(std::time::Duration::from_secs(1));
            false
        }
    });
    if shared {
        Ok(())
    } else {
        read().map(|_| ())
    }
}

#[cfg(windows)]
fn copy_shared_memory() -> Result<Vec<u8>, String> {
    use edge_monitor::platform::{wide, BusLock, Handle};
    use windows_sys::Win32::System::Memory::*;

    let missing = || "HWiNFO's shared data was not found".to_string();
    let name = wide(r"Global\HWiNFO_SENS_SM2");
    let map = unsafe { OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr()) };
    if map.is_null() {
        return Err(missing());
    }
    let map = Handle(map);
    // HWiNFO holds this lock while it writes.
    let lock = BusLock::open(r"Global\HWiNFO_SM2_MUTEX").ok_or_else(missing)?;
    let _writing = lock.take().ok_or("HWiNFO was busy")?;
    unsafe {
        let view = MapViewOfFile(map.0, FILE_MAP_READ, 0, 0, 0);
        if view.Value.is_null() {
            return Err(missing());
        }
        let mut region = MEMORY_BASIC_INFORMATION::default();
        VirtualQuery(view.Value, &mut region, size_of::<MEMORY_BASIC_INFORMATION>());
        // SAFETY: the view is mapped for `RegionSize` bytes until it is unmapped below.
        let copy = std::slice::from_raw_parts(view.Value.cast::<u8>(), region.RegionSize).to_vec();
        UnmapViewOfFile(view);
        Ok(copy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let (sensor, reading, reading_size) = (44usize, 308usize, 460usize);
        let mut m = vec![0u8; reading + reading_size];
        m[..4].copy_from_slice(b"HWiS");
        for (i, v) in [sensor, 264, 1, reading, reading_size, 1].iter().enumerate() {
            m[20 + i * 4..24 + i * 4].copy_from_slice(&(*v as u32).to_le_bytes());
        }
        m[sensor + 8..sensor + 11].copy_from_slice(b"CPU");
        m[reading + 12..reading + 16].copy_from_slice(b"Tdie");
        m[reading + 268..reading + 270].copy_from_slice(b"\xB0C");
        m[reading + 284..reading + 292].copy_from_slice(&65.5f64.to_le_bytes());
        m
    }

    #[test]
    fn reads_a_value() {
        let expected = Reading { sensor: "CPU".into(), label: "Tdie".into(), unit: "°C".into(), value: 65.5 };
        assert_eq!(parse(&sample()), Ok(vec![expected]));
    }

    #[test]
    fn reads_the_degree_sign_in_both_encodings() {
        assert_eq!(decode(b"\xB0C"), "°C");
        assert_eq!(decode("°C".as_bytes()), "°C");
    }

    #[test]
    fn broken_data_is_an_error_and_not_a_crash() {
        let whole = sample();
        for length in 0..whole.len() - 200 {
            assert!(parse(&whole[..length]).is_err());
        }
        assert!(parse(&[b"DEAD".as_slice(), &whole[4..]].concat()).is_err());
    }
}
