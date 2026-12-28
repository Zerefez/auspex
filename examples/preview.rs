//! Saves every state as a PNG, with sample values: cargo run --example preview -- <folder>

use edge_monitor::design_system::components::Sample;
use edge_monitor::design_system::{Side, Tone};
use edge_monitor::features::cpu::CpuReading;
use edge_monitor::features::fans::BoardFans;
use edge_monitor::features::gpu::GpuReading;
use edge_monitor::features::memory::MemoryReading;
use edge_monitor::widget::{render, Snapshot, Style, View};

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
            memory_gib: Some(2.6 + 8.0 * busy),
            fan_rpm: Some(1900.0 * busy),
            fan_percent: Some(70.0 * busy),
            history: history(gpu.0),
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
    let missing = Snapshot { problem: Some("PawnIO is not installed"), ..Default::default() };
    let states = [
        ("cool", sample(0.0, (58.0, Tone::Cool), (51.0, Tone::Cool), Tone::Cool)),
        ("warm", sample(0.6, (82.0, Tone::Warm), (73.0, Tone::Cool), Tone::Cool)),
        ("hot", sample(1.0, (93.0, Tone::Hot), (78.0, Tone::Warm), Tone::Warm)),
        ("missing", missing),
    ];
    for (name, snapshot) in &states {
        for view in [View::Hidden, View::Peek, View::Open] {
            for (side, scale) in [(Side::Right, 1.0), (Side::Left, 1.0), (Side::Right, 1.5)] {
                let picture = render(view, snapshot, Style { side, scale, pinned: *name == "warm" });
                let file = format!("{name}-{view:?}-{side:?}-{:.0}.png", scale * 100.0).to_lowercase();
                picture.save_png(folder.join(file)).expect("could not save");
            }
        }
    }
}
