use super::BoardFans;
use crate::platform::wmi::{Row, Wmi};

const FAN_METHODS: &str = "LENOVO_FAN_METHOD";
const OTHER_METHODS: &str = "LENOVO_OTHER_METHOD";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TableRow {
    sensor: u32,
    fan: u32,
    most_rpm: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Generation {
    First,
    Second,
    Third,
}

impl Generation {
    fn of(table: &[TableRow]) -> Option<Self> {
        let has = |sensor, fan| table.iter().any(|row| (row.sensor, row.fan) == (sensor, fan));
        [Generation::Third, Generation::Second, Generation::First].into_iter().find(|generation| {
            let [cpu, gpu] = match generation {
                Generation::Third => [(4, 1), (5, 2)],
                Generation::Second => [(3, 0), (4, 1)],
                Generation::First => [(0, 0), (0, 1)],
            };
            has(cpu.0, cpu.1) && has(gpu.0, gpu.1)
        })
    }

    fn class(self) -> &'static str {
        match self {
            Generation::First | Generation::Second => FAN_METHODS,
            Generation::Third => OTHER_METHODS,
        }
    }
}

pub struct LenovoFans {
    wmi: Wmi,
    path: String,
    generation: Generation,
    most_rpm: Option<f64>,
}

impl LenovoFans {
    pub fn open() -> Option<Self> {
        let wmi = Wmi::connect(r"root\WMI")?;
        let rows = wmi.rows("SELECT * FROM LENOVO_FAN_TABLE_DATA");
        let most_rpm = |row: &Row| row.number("CurrentFanMaxSpeed").or_else(|| row.number("DefaultFanMaxSpeed"));
        let table: Vec<_> = rows
            .iter()
            .filter_map(|row| {
                let (sensor, fan) = (row.number("Sensor_ID")?, row.number("Fan_Id")?);
                Some(TableRow { sensor, fan, most_rpm: most_rpm(row) })
            })
            .collect();
        let generation = Generation::of(&table)?;
        let path = wmi.rows(&format!("SELECT * FROM {}", generation.class())).first()?.path()?;
        Some(LenovoFans { wmi, path, generation, most_rpm: fastest(&table) })
    }

    pub fn read(&self) -> BoardFans {
        const CPU_FAN: u32 = 0;
        const GPU_FAN: u32 = 1;
        const CPU_FAN_FEATURE: u32 = 0x0403_0001;
        const GPU_FAN_FEATURE: u32 = 0x0403_0002;
        let [cpu, gpu] = match self.generation {
            Generation::First | Generation::Second => {
                [CPU_FAN, GPU_FAN].map(|fan| self.ask("Fan_GetCurrentFanSpeed", ("FanID", fan), "CurrentFanSpeed"))
            }
            Generation::Third => {
                [CPU_FAN_FEATURE, GPU_FAN_FEATURE].map(|feature| self.ask("GetFeatureValue", ("IDs", feature), "Value"))
            }
        };
        BoardFans { cpu, gpu, most_rpm: self.most_rpm, ..Default::default() }
    }

    fn ask(&self, method: &str, input: (&str, u32), output: &str) -> Option<f64> {
        let answer = self.wmi.call(self.generation.class(), &self.path, method, input)?;
        answer.number(output).map(f64::from)
    }
}

fn fastest(table: &[TableRow]) -> Option<f64> {
    table.iter().filter_map(|row| row.most_rpm).max().filter(|rpm| *rpm > 0).map(f64::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &[(u32, u32)]) -> Vec<TableRow> {
        rows.iter().map(|&(sensor, fan)| TableRow { sensor, fan, most_rpm: Some(100 * sensor) }).collect()
    }

    #[test]
    fn the_fan_table_tells_the_generation() {
        assert_eq!(Generation::of(&table(&[(0, 0), (4, 1), (5, 2)])), Some(Generation::Third));
        assert_eq!(Generation::of(&table(&[(3, 0), (4, 1)])), Some(Generation::Second));
        assert_eq!(Generation::of(&table(&[(0, 0), (0, 1)])), Some(Generation::First));
        assert_eq!(Generation::of(&table(&[(3, 0)])), None);
        assert_eq!(Generation::of(&[]), None);
    }

    #[test]
    fn the_largest_row_is_full_speed() {
        assert_eq!(fastest(&table(&[(3, 0), (44, 1)])), Some(4400.0));
        assert_eq!(fastest(&table(&[(0, 0)])), None);
        assert_eq!(fastest(&[]), None);
    }
}
