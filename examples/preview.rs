//! Saves every state as a PNG, with sample values: cargo run --example preview -- <folder>

use zervitor::design_system::components::Sample;
use zervitor::design_system::{Side, Theme, Tone, Zoom};
use zervitor::features::cpu::CpuReading;
use zervitor::features::fans::BoardFans;
use zervitor::features::gpu::GpuReading;
use zervitor::features::memory::MemoryReading;
use zervitor::features::programs::{List, Row, Status as Doing, Use, Wish};
use zervitor::features::update::{Manager, Status, Version};
use zervitor::widget::{render, scroll, Problem, Reading, Shown, Snapshot, Style, View};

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
            cores_only: false,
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
            megahertz: Some(600.0 + 1600.0 * busy),
            history: history(cpu.0 - 8.0),
            tone: gpu.1,
            ..Default::default()
        },
        memory: MemoryReading {
            used: Some(13.4 + 13.0 * busy),
            usable: Some(31.2),
            installed: Some(32.0),
            tone: memory,
        },
        fans: BoardFans { cpu: Some(604.0 + 1500.0 * busy), pump: Some(8727.0), ..Default::default() },
        problem: None,
        needs_power_permission: false,
    }
}

/// (name, MB, percent of the processor, what the user picked, what it does)
type Program = (&'static str, u64, f64, Wish, Doing);

fn programs(programs: Vec<Program>) -> List {
    let row = |(name, megabytes, percent, wish, status): Program| Row {
        key: name.into(),
        name: name.into(),
        memory: megabytes << 20,
        processor: percent / 100.0,
        wish,
        can_pause: name != "Cloud Drive" && status != Doing::CantPause,
        can_close: !matches!(status, Doing::Runs(Use::OnScreen | Use::Sound | Use::Commands | Use::StartedOther)),
        status,
    };
    List { rows: programs.into_iter().map(row).collect(), left_alone: 49, is_known: true }
}

/// A usual evening, and everything that can go differently.
fn samples() -> [List; 3] {
    use Doing::*;
    let usual = vec![
        ("Browser", 3049, 7.6, Wish::Keep, Runs(Use::OnScreen)),
        ("Music", 536, 1.2, Wish::Keep, Runs(Use::Sound)),
        ("Game Store", 412, 0.4, Wish::Keep, Runs(Use::Nothing)),
        ("Cloud Drive", 165, 3.0, Wish::Keep, Runs(Use::Busy)),
        ("Phone Link", 43, 0.0, Wish::Pause, Runs(Use::Nothing)),
        ("Chat", 2, 0.0, Wish::Pause, Paused),
        ("Mail", 0, 0.0, Wish::Pause, Paused),
        ("Updater", 0, 0.0, Wish::Close, Closed { kept_off: true }),
        ("Notes", 0, 0.0, Wish::Close, Closed { kept_off: false }),
    ];
    let odd = vec![
        ("A program with quite a long name for a list", 1023, 100.0, Wish::Keep, Runs(Use::Busy)),
        ("Terminal", 999, 24.5, Wish::Keep, Runs(Use::Commands)),
        ("Painter", 204, 0.0, Wish::Keep, Runs(Use::Clipboard)),
        ("Launcher", 188, 0.0, Wish::Pause, Runs(Use::StartedOther)),
        ("Hotkey Helper", 31, 0.0, Wish::Keep, CantPause),
        ("Editor", 640, 0.0, Wish::Keep, WantsToStay),
        ("Old Tool", 77, 0.2, Wish::Keep, StillRuns),
        ("Video Player", 312, 0.1, Wish::Keep, Closing),
        ("Updater", 12, 0.0, Wish::Close, Back(Some("Browser".into()))),
        ("Assistant", 9, 0.0, Wish::Close, Back(Some("A program with a long name".into()))),
        ("Sync", 8, 0.0, Wish::Close, Back(None)),
        ("Game Launcher", 0, 0.0, Wish::Close, ClosedForNow),
        ("Printer Helper", 0, 0.0, Wish::Keep, Ended),
    ];
    [programs(usual.clone()), programs(odd), programs(usual[..3].to_vec())]
}

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    let missing = Snapshot { problem: Some(Problem::NoDriver), ..Default::default() };
    let no_driver = Snapshot {
        cpu: CpuReading {
            name: "Ryzen 7 9800X3D".into(),
            load: Some(6.0),
            watts: Some(38.4),
            megahertz: Some(4988.0),
            ..Default::default()
        },
        // The load and clock of Intel's come without PawnIO, but the temperature doesn't.
        built_in_gpu: GpuReading {
            name: "UHD Graphics 770".into(),
            built_in: true,
            load: Some(4.0),
            megahertz: Some(300.0),
            ..Default::default()
        },
        fans: BoardFans::default(),
        problem: Some(Problem::NoDriver),
        ..sample(0.0, (57.6, Tone::Cool), (51.0, Tone::Cool), Tone::Cool)
    };
    let no_fan_driver = Snapshot {
        cpu: CpuReading { name: "Core i7-13700K".into(), ..no_driver.cpu.clone() },
        problem: Some(Problem::NoFanDriver),
        ..no_driver.clone()
    };
    let arm = Snapshot {
        cpu: CpuReading {
            name: "Snapdragon X Elite".into(),
            cores_only: true,
            watts: Some(5.2),
            ..no_driver.cpu.clone()
        },
        gpu: GpuReading { name: "Adreno X1-85".into(), load: Some(12.0), built_in: true, ..Default::default() },
        problem: Some(Problem::NoCpuSensors),
        ..no_driver.clone()
    };
    let linux = Snapshot {
        cpu: CpuReading { name: "Ryzen 7 9800X3D".into(), watts: None, ..no_driver.cpu.clone() },
        problem: None,
        needs_power_permission: true,
        ..sample(0.0, (57.6, Tone::Cool), (51.0, Tone::Cool), Tone::Cool)
    };
    let laptop = sample(0.0, (57.6, Tone::Cool), (51.0, Tone::Cool), Tone::Cool);
    let laptop = Snapshot {
        cpu: CpuReading { name: "Core i7-12700H".into(), watts: Some(14.2), ..laptop.cpu },
        gpu: GpuReading {
            name: "GeForce RTX 3070 Laptop".into(),
            load: Some(0.0),
            watts: Some(0.0),
            max_watts: Some(140.0),
            memory_gib: Some(0.0),
            memory_total_gib: Some(8.0),
            ..Default::default()
        },
        built_in_gpu: GpuReading {
            name: "Iris Xe Graphics".into(),
            built_in: true,
            celsius: Some(55.0),
            load: Some(8.0),
            watts: Some(0.2),
            megahertz: Some(1400.0),
            history: history(55.0),
            ..Default::default()
        },
        fans: BoardFans { cpu: Some(2100.0), gpu: Some(1900.0), in_laptop: true, ..Default::default() },
        ..laptop
    };
    let states = [
        ("cool", sample(0.0, (57.6, Tone::Cool), (51.0, Tone::Cool), Tone::Cool)),
        ("warm", sample(0.6, (81.1, Tone::Warm), (73.0, Tone::Cool), Tone::Cool)),
        ("hot", sample(1.0, (100.8, Tone::Hot), (78.0, Tone::Warm), Tone::Warm)),
        ("missing", missing),
        ("nodriver", no_driver),
        ("nofandriver", no_fan_driver),
        ("arm", arm),
        ("linux", linux),
        ("laptop", laptop),
    ];
    let few = Shown::default().toggled(Reading::Gpu).toggled(Reading::Fans);
    let one = [Reading::Cpu, Reading::Gpu, Reading::Fans, Reading::Memory].into_iter();
    let one = one.fold(Shown::default(), Shown::toggled);
    let both = Shown::default().toggled(Reading::BuiltInGpu);
    let choices = [("all", Shown::default()), ("few", few), ("one", one), ("igpu", both)];
    let [usual, odd, short] = samples();
    for (name, snapshot) in &states {
        let (list, first_row) = match *name {
            "warm" => (&usual, 2),
            "hot" => (&odd, 0),
            "nodriver" => (&odd, 6),
            "nofandriver" => (&short, 0),
            "missing" => (&List::default(), 0),
            _ => (&usual, 0),
        };
        for view in [View::Hidden, View::Peek, View::Open, View::Settings, View::Programs] {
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
                            over_full_screen: flag,
                            installing: *name == "missing",
                            update: match *name {
                                "cool" => Status::Latest,
                                "warm" => Status::Ready(Version(0, 3, 0)),
                                "hot" => Status::Installing(Version(0, 3, 0)),
                                "missing" => Status::CheckFailed,
                                _ => Status::Managed(Manager::Winget),
                            },
                            first_row,
                        };
                        // Not further than the app would go.
                        let style = Style { first_row: scroll(snapshot, list, style, 0), ..style };
                        let picture = render(view, snapshot, list, style);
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
