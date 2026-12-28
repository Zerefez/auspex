//! Saves every state as a PNG, with sample values: cargo run --example preview -- <folder>

use auspex::design_system::components::Sample;
use auspex::design_system::{Side, Theme, Tone, Zoom};
use auspex::features::cpu::CpuReading;
use auspex::features::fans::BoardFans;
use auspex::features::gpu::GpuReading;
use auspex::features::memory::MemoryReading;
use auspex::features::update::{Status, Version};
use auspex::widget::{render, Problem, Reading, Shown, Snapshot, Style, View};

fn history(now: f64) -> Vec<Sample> {
    let celsius = |age: f32| now as f32 - age * 0.12 + (age * 0.7).sin() * 1.6;
    (0..=60).rev().map(|age| Sample { age: age as f32, celsius: celsius(age as f32) }).collect()
}

/// `busy` goes from 0 (idle) to 1 (full load).
fn sample(busy: f64, cpu: (f64, Tone), gpu: (f64, Tone), memory: Tone) -> Snapshot {
    Snapshot {
        cpu: CpuReading {
            name: "Ryzen 7 9800X3D".into(),
            celsius: Some(cpu.0),
            load: Some(6.0 + 92.0 * busy),
            watts: Some(37.0 + 110.0 * busy),
            megahertz: Some(5225.0),
            history: history(cpu.0),
            tone: cpu.1,
        },
        gpu: GpuReading {
            name: "GeForce RTX 5070".into(),
            celsius: Some(gpu.0),
            load: Some(3.0 + 95.0 * busy),
            watts: Some(35.0 + 205.0 * busy),
            max_watts: Some(250.0),
            megahertz: Some(922.5 + 1890.0 * busy),
            memory_gib: Some(2.6 + 8.0 * busy),
            memory_total_gib: Some(11.7),
            fan_rpm: Some(1900.0 * busy),
            fan_percent: Some(70.0 * busy),
            history: history(gpu.0),
            tone: gpu.1,
            ..Default::default()
        },
        has_built_in_gpu: true,
        built_in_gpu: GpuReading {
            name: "Radeon Graphics".into(),
            built_in: true,
            celsius: Some(cpu.0 - 8.0),
            load: Some(30.0 * busy),
            watts: Some(3.0 + 20.0 * busy),
            tone: gpu.1,
            ..Default::default()
        },
        memory: MemoryReading {
            used: Some(13.4 + 13.0 * busy),
            usable: Some(31.2),
            installed: Some(32.0),
            tone: memory,
        },
        fans: BoardFans { cpu: Some(604.0 + 1500.0 * busy), pump: Some(8727.0) },
        problem: None,
    }
}

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    let missing = Snapshot { problem: Some(Problem::NoDriver), ..Default::default() };
    let no_driver = Snapshot {
        cpu: CpuReading { name: "Ryzen 7 9800X3D".into(), load: Some(6.0), ..Default::default() },
        fans: BoardFans::default(),
        problem: Some(Problem::NoDriver),
        ..sample(0.0, (58.0, Tone::Cool), (51.0, Tone::Cool), Tone::Cool)
    };
    let no_fan_driver = Snapshot {
        cpu: CpuReading { name: "Core i7-13700K".into(), ..no_driver.cpu.clone() },
        problem: Some(Problem::NoFanDriver),
        ..no_driver.clone()
    };
    let states = [
        ("cool", sample(0.0, (58.0, Tone::Cool), (51.0, Tone::Cool), Tone::Cool)),
        ("warm", sample(0.6, (82.0, Tone::Warm), (73.0, Tone::Cool), Tone::Cool)),
        ("hot", sample(1.0, (93.0, Tone::Hot), (78.0, Tone::Warm), Tone::Warm)),
        ("missing", missing),
        ("nodriver", no_driver),
        ("nofandriver", no_fan_driver),
    ];
    let few = Shown::default().toggled(Reading::Gpu).toggled(Reading::Fans);
    let one = [Reading::Cpu, Reading::Gpu, Reading::Fans, Reading::Memory].into_iter();
    let one = one.fold(Shown::default(), Shown::toggled);
    let both = Shown::default().toggled(Reading::BuiltInGpu);
    let choices = [("all", Shown::default()), ("few", few), ("one", one), ("igpu", both)];
    for (name, snapshot) in &states {
        for view in [View::Hidden, View::Peek, View::Open, View::Settings] {
            for (side, scale) in [(Side::Right, 1.0), (Side::Left, 1.0), (Side::Right, 1.5)] {
                for theme in Theme::ALL {
                    for (count, shown) in choices {
                        let flag = *name == "warm";
                        let style = Style {
                            side,
                            scale: if view == View::Hidden { scale } else { scale * Zoom::default().factor() },
                            pinned: flag,
                            theme,
                            zoom: Zoom::default(),
                            shown,
                            starts_with_windows: flag,
                            installing: *name == "missing",
                            update: match *name {
                                "cool" => Status::Latest,
                                "warm" => Status::Ready(Version(0, 3, 0)),
                                "hot" => Status::Installing(Version(0, 3, 0)),
                                "missing" => Status::CheckFailed,
                                _ => Status::Unknown,
                            },
                        };
                        let picture = render(view, snapshot, style);
                        let percent = scale * 100.0;
                        let file =
                            format!("{theme:?}-{name}-{view:?}-{count}-{side:?}-{percent:.0}.png").to_lowercase();
                        picture.save_png(folder.join(file)).expect("could not save");
                    }
                }
            }
        }
    }
}
