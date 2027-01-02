use super::asus::AsusFans;
use super::lenovo::LenovoFans;
use super::BoardFans;
use crate::platform::{is_laptop, registry};

pub enum LaptopFans {
    Asus(AsusFans),
    Lenovo(LenovoFans),
}

impl LaptopFans {
    pub fn open() -> Result<Self, String> {
        if !is_laptop() {
            return Err("this is not a laptop".into());
        }
        let maker = registry::pc_maker().to_uppercase();
        if maker.starts_with("ASUS") {
            AsusFans::open().map(LaptopFans::Asus)
        } else if maker == "LENOVO" {
            LenovoFans::open().map(LaptopFans::Lenovo).ok_or("the firmware of Lenovo does not tell them".into())
        } else {
            Err(format!("not known how to read them from {maker}"))
        }
    }

    pub fn read(&self) -> BoardFans {
        let fans = match self {
            LaptopFans::Asus(fans) => fans.read(),
            LaptopFans::Lenovo(fans) => fans.read(),
        };
        BoardFans { in_laptop: true, ..fans }
    }

    pub fn details(&self) -> String {
        match self {
            LaptopFans::Asus(fans) => fans.details(),
            LaptopFans::Lenovo(_) => "Lenovo".into(),
        }
    }
}
