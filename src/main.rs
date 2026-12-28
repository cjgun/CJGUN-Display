#![cfg_attr(
    all(windows, not(test), not(feature = "video-probe")),
    windows_subsystem = "windows"
)]
#![cfg_attr(any(not(windows), feature = "video-probe"), allow(dead_code))]
mod assets;
mod clip;
#[cfg(windows)]
mod clip_job;
#[cfg(windows)]
mod codec;
mod compact;
mod data;
#[cfg(windows)]
mod desktop;
#[cfg(any(test, windows))]
mod favorites;
#[cfg(any(test, windows))]
mod gallery;
#[cfg(windows)]
mod host;
#[cfg(all(windows, feature = "video-probe"))]
mod media;
mod metrics;
#[cfg(windows)]
mod motion;
#[cfg(all(windows, feature = "video-probe"))]
mod movie;
#[cfg(windows)]
mod nvml;
#[cfg(windows)]
mod output;
mod package;
mod panel;
mod recovery;
mod render;
#[cfg(any(feature = "video-probe", test))]
mod selection;
#[cfg(windows)]
mod sensors;
mod settings;
#[cfg(windows)]
mod shell;
mod stream;
mod studio;
mod theme;
#[cfg(any(feature = "video-probe", test))]
mod video;
use render::Engine;
use std::time::Instant;

const SCENES: [&[u8]; 4] = [
    include_bytes!("../themes/magma.cjtheme"),
    include_bytes!("../themes/north.cjtheme"),
    include_bytes!("../themes/pulsar.cjtheme"),
    include_bytes!("../themes/telemetry.cjtheme"),
];

const ALTERNATES: [&[u8]; 4] = [
    include_bytes!("../themes/magma-portrait.cjtheme"),
    include_bytes!("../themes/north-portrait.cjtheme"),
    include_bytes!("../themes/pulsar-landscape.cjtheme"),
    include_bytes!("../themes/telemetry-landscape.cjtheme"),
];
fn builtin(id: usize, landscape: bool) -> Option<&'static [u8]> {
    let layouts = if (id < 2) == landscape {
        SCENES
    } else {
        ALTERNATES
    };
    layouts.get(id).copied()
}
fn identify(bytes: &[u8]) -> Option<usize> {
    (0..SCENES.len()).find(|&id| bytes == SCENES[id] || bytes == ALTERNATES[id])
}
#[test]
fn desktop_version_matches_package() {
    let label = env!("CARGO_PKG_VERSION").replace("-rc.", " RC");
    assert!(include_str!("../ui/index.html").contains(&format!("<small>{label}</small>")));
}

#[test]
fn paired_layouts() {
    for id in 0..SCENES.len() {
        let a = builtin(id, false).unwrap();
        let b = builtin(id, true).unwrap();
        assert_eq!(identify(a), Some(id));
        assert_eq!(identify(b), Some(id));
        let portrait = Engine::new(a).unwrap().theme;
        let landscape = Engine::new(b).unwrap().theme;
        assert!(!portrait.landscape() && landscape.landscape());
        assert_eq!(portrait.name, landscape.name);
        let sensors = |t: &theme::Theme| {
            let mut keys = t
                .widgets
                .iter()
                .map(|w| w.sensor.clone())
                .collect::<Vec<_>>();
            keys.sort();
            keys
        };
        assert_eq!(sensors(&portrait), sensors(&landscape));
    }
}

#[cfg(all(windows, feature = "video-probe"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    media::run()
}
#[cfg(not(all(windows, feature = "video-probe")))]
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() >= 2 && args[1] == "--bench" {
        bench();
        return;
    }
    if args.len() == 4 && (args[1] == "--render" || args[1] == "--wire") {
        let mut engine = package::Package::read(std::path::Path::new(&args[2]), None)
            .and_then(|p| p.engine(p.first()))
            .expect("Read theme");
        for i in 0..60 {
            let mut d = data::sample(i);
            data::clock(&mut d, engine.theme.seconds);
            engine.update(&d);
        }
        if args[1] == "--wire" {
            let mut d = data::sample(59);
            d["time"] = serde_json::json!("12:42:18");
            d["day"] = serde_json::json!("ПОНЕДЕЛЬНИК");
            d["date"] = serde_json::json!("28.12.2026");
            let start = Instant::now();
            engine.update(&d);
            engine.prepare(false);
            let png = engine.packet(&mut false).expect("Frame");
            println!(
                "{} {} {}",
                engine.theme.name,
                start.elapsed().as_micros(),
                png.len()
            );
            std::fs::write(&args[3], png).expect("Write native frame");
        } else {
            std::fs::write(&args[3], engine.png()).expect("Write PNG");
        }
        return;
    }
    #[cfg(windows)]
    desktop::run();
    #[cfg(not(windows))]
    println!("--bench | --render file.cjtheme preview.png");
}
fn bench() {
    for bytes in SCENES {
        let mut e = Engine::new(bytes).unwrap();
        let mut timing = [vec![], vec![], vec![], vec![], vec![]];
        let mut sizes = [0; 2];
        for i in 0..90 {
            let mut d = data::sample(i);
            data::clock(&mut d, true);
            let start = Instant::now();
            assert!(e.update(&d));
            e.prepare(false);
            let draw = start.elapsed();
            let start = Instant::now();
            let jpeg = e.jpeg().unwrap();
            let jpg = start.elapsed();
            let start = Instant::now();
            let png = e.packet_png();
            let lossless = start.elapsed();
            if i >= 60 {
                for (ts, t) in
                    timing
                        .iter_mut()
                        .zip([draw, jpg, lossless, draw + jpg, draw + lossless])
                {
                    ts.push(t.as_micros())
                }
                sizes[0] += jpeg.len();
                sizes[1] += png.len();
            }
        }
        let mut fixed = Engine::new(bytes).unwrap();
        let mut d = data::sample(0);
        d["down"] = serde_json::Value::Null;
        let changed = (0..100).filter(|_| fixed.update(&d)).count();
        let mut medians = vec![];
        for a in &mut timing {
            a.sort();
            medians.push(a[15]);
        }
        println!("{} draw/jpeg/png/total us {:?} p95 jpg/png {:?} us JPEG/PNG bytes {:?} repeat renders {changed}/100",e.theme.name,medians,[timing[3][28],timing[4][28]],sizes.map(|s|s/30));
    }
}
#[test]
fn load_all() {
    for bytes in SCENES {
        let mut e = Engine::new(bytes).unwrap();
        assert!(e.update(&data::sample(1)));
        e.prepare(false);
        let j = e.jpeg().unwrap();
        assert!(j.starts_with(&[255, 216]) && j.ends_with(&[255, 217]));
        assert!(e.update(&data::sample(5)));
        e.prepare(false);
        assert_ne!(j, e.jpeg().unwrap());
    }
    assert!(Engine::new(&SCENES[1][..200]).is_err());
}
#[test]
fn skip_unchanged() {
    let mut e = Engine::new(SCENES[0]).unwrap();
    let d = serde_json::json!({"cpu":23.3});
    assert!(e.update(&d));
    assert!(!e.update(&d));
    assert!(!e.update(&serde_json::json!({"cpu":23.4})));
    assert!(e.update(&serde_json::json!({"cpu":24})));
    assert_eq!(data::label(&d, "GPULOAD", true), "-");
}

#[test]
fn wire_images() {
    for bytes in SCENES.into_iter().chain(ALTERNATES) {
        let mut e = Engine::new(bytes).unwrap();
        let mut d = data::sample(14);
        d["time"] = serde_json::json!("12:59:48");
        e.update(&d);
        e.prepare(false);
        let b = e.packet_png();
        let p = png::Decoder::new(std::io::Cursor::new(&b))
            .read_info()
            .unwrap();
        assert_eq!((p.info().width, p.info().height), (480, 1920));
        assert_eq!(p.info().color_type, png::ColorType::Rgba);
        assert!(
            b.len() <= panel::PNG_LIMIT,
            "{}: {} bytes",
            e.theme.name,
            b.len()
        );
        e.prepare(true);
        assert_ne!(e.packet_png(), b);
    }
}

#[test]
#[cfg(windows)]
fn host_samples() {
    let mut system = data::System::default();
    let a = system.read(false, true);
    assert!(a["memory"][1].as_f64().unwrap() > 0.);
    std::thread::sleep(std::time::Duration::from_millis(650));
    let b = system.read(false, true);
    assert!(b["cpu"]
        .as_f64()
        .map(|n| (0.0..=100.0).contains(&n))
        .unwrap_or(false));
    assert!(b["gpu"].is_null());
}

#[test]
#[cfg(windows)]
fn windows_inventory() {
    let mut system = data::System::default();
    let mut read = Vec::new();
    let mut draw = Vec::new();
    let mut engine = Engine::new(SCENES[3]).unwrap();
    let mut d = serde_json::Value::Null;
    let mut init = 0;
    for i in 0..9 {
        if i != 0 {
            std::thread::sleep(std::time::Duration::from_millis(250))
        }
        let start = Instant::now();
        d = system.capture(true, true, true, true, true, true);
        data::clock(&mut d, true);
        metrics::attach(&mut d, &metrics::defaults());
        if i == 0 {
            init = start.elapsed().as_micros()
        } else {
            read.push(start.elapsed().as_micros())
        }
        let start = Instant::now();
        engine.update(&d);
        engine.prepare(false);
        let frame = engine.packet(&mut false).unwrap();
        assert!(!frame.is_empty());
        if i != 0 {
            draw.push(start.elapsed().as_micros())
        }
    }
    let map = d["metrics"].as_object().unwrap();
    for group in ["CPU", "GPU", "Память", "Сеть", "Диски", "Система"] {
        let list = map
            .iter()
            .filter(|(k, m)| !k.starts_with("SLOT_") && m["group"] == group)
            .collect::<Vec<_>>();
        let missing = list
            .iter()
            .filter(|(_, m)| m["value"].is_null())
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>();
        println!(
            "{group} {}/{} missing={:?}",
            list.len() - missing.len(),
            list.len(),
            missing
        );
    }
    read.sort();
    draw.sort();
    println!("init_us={init} samples_us={read:?} frames_us={draw:?}");
    assert!(data::value(&d, "RAMFREE").is_some());
    assert!(data::value(&d, "CPULOAD").is_some());
    assert!(data::value(&d, "PROCESSES").is_some());
}

#[test]
#[cfg(windows)]
fn cost_by_source() {
    let mut system = data::System::default();
    let _ = system.capture(true, true, true, true, true, true);
    for (name, g, h, net, extras) in [
        ("CPU", false, true, false, false),
        ("host", false, true, true, true),
        ("GPU", true, false, false, false),
        ("NVML", true, false, false, true),
        ("all", true, true, true, true),
    ] {
        let mut time = vec![];
        for _ in 0..3 {
            let at = Instant::now();
            let mut d = system.capture(g, h, net, extras, false, extras);
            if h && g {
                metrics::attach(&mut d, &metrics::defaults())
            }
            time.push(at.elapsed().as_micros());
        }
        println!("{name} us {time:?}");
    }
}
