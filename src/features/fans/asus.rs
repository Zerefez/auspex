use super::BoardFans;
use crate::platform::wmi::{Row, Wmi};

const CLASS: &str = "AsusAtkWmi_WMNB";
const CPU_FAN: u32 = 0x0011_0013;
const GPU_FAN: u32 = 0x0011_0014;
const MIDDLE_FAN: u32 = 0x0011_0031;
const FANS: [u32; 3] = [CPU_FAN, GPU_FAN, MIDDLE_FAN];

pub struct AsusFans {
    wmi: Wmi,
    path: String,
}

impl AsusFans {
    pub fn open() -> Result<Self, String> {
        let wmi = Wmi::connect(r"root\WMI").ok_or("WMI did not answer")?;
        let rows = wmi.rows(&format!("SELECT * FROM {CLASS}"));
        let path = rows.first().and_then(Row::path).ok_or("the firmware of ASUS is not there")?;
        let fans = AsusFans { wmi, path };
        match fans.speed(CPU_FAN) {
            Some(_) => Ok(fans),
            None => Err(format!("no CPU fan, {}", fans.details())),
        }
    }

    pub fn read(&self) -> BoardFans {
        let [cpu, gpu, middle] = FANS.map(|fan| self.speed(fan));
        BoardFans { cpu, gpu, middle, ..Default::default() }
    }

    pub fn details(&self) -> String {
        let answers = FANS.map(|fan| self.status(fan).map_or("nothing".into(), |status| format!("{status:#010x}")));
        format!("ASUS answers {}", answers.join(", "))
    }

    fn speed(&self, fan: u32) -> Option<f64> {
        rpm(self.status(fan)?)
    }

    fn status(&self, fan: u32) -> Option<u32> {
        self.wmi.call(CLASS, &self.path, "DSTS", ("Device_ID", fan))?.number("device_status")
    }
}

fn rpm(status: u32) -> Option<f64> {
    const EXISTS: u32 = 1 << 16;
    const HUNDREDS: u32 = 0xFFFF;
    const FAILURES: [u32; 2] = [0xFFFF_FFFF, 0xFFFF_FFFE];
    let is_there = status & EXISTS != 0 && !FAILURES.contains(&status);
    is_there.then(|| f64::from(status & HUNDREDS) * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fan_tells_its_speed_in_hundreds() {
        assert_eq!(rpm(0x0001_0017), Some(2300.0));
        assert_eq!(rpm(0x0001_0000), Some(0.0), "it stands still");
        assert_eq!(rpm(0x0009_0032), Some(5000.0), "another bit says that it runs at full speed");
        assert_eq!(rpm(0x0000_0000), None, "there is no such fan");
        assert_eq!(rpm(0xFFFF_FFFE), None, "the firmware does not know the question");
        assert_eq!(rpm(0xFFFF_FFFF), None);
    }
}
