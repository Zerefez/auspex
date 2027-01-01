use super::sysfs;
use std::path::{Path, PathBuf};

/// One sensor chip. Its files have names like "temp1_input" and "temp1_label":
/// https://docs.kernel.org/hwmon/sysfs-interface.html
#[derive(Clone, Debug)]
pub struct Hwmon {
    name: String,
    folder: PathBuf,
}

impl Hwmon {
    pub fn all() -> Vec<Self> {
        Self::all_in(Path::new("/sys/class/hwmon"))
    }

    /// The numbers of the folders change from start to start, so only the names say what is what.
    pub fn all_in(class: &Path) -> Vec<Self> {
        let open = |(_, folder): (String, PathBuf)| Some(Hwmon { name: sysfs::text(folder.join("name"))?, folder });
        sysfs::folder(class).into_iter().filter_map(open).collect()
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.folder.join(name)
    }

    pub fn read(&self, name: &str) -> Option<f64> {
        sysfs::number(self.file(name))
    }

    /// Which sensors of a kind, such as "temp" or "fan", the chip has.
    pub fn numbers(&self, kind: &str) -> Vec<u32> {
        let number = |name: &str| name.strip_prefix(kind)?.strip_suffix("_input")?.parse().ok();
        let mut numbers: Vec<_> = sysfs::folder(&self.folder).iter().filter_map(|(name, _)| number(name)).collect();
        numbers.sort_unstable();
        numbers
    }

    /// The first sensor of a kind whose label fits.
    pub fn labelled(&self, kind: &str, fits: impl Fn(&str) -> bool) -> Option<u32> {
        let label = |number: &u32| sysfs::text(self.file(&format!("{kind}{number}_label")));
        self.numbers(kind).into_iter().find(|number| label(number).is_some_and(|label| fits(&label)))
    }
}
