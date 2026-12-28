#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]
mod data;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod host;
#[cfg(windows)]
mod nvml;
mod panel;
mod render;
mod theme;
use render::Engine;
use std::time::Instant;

const SCENES: [&[u8]; 3] = [
    include_bytes!("../themes/magma.cjtheme"),
    include_bytes!("../themes/north.cjtheme"),
    include_bytes!("../themes/pulsar.cjtheme"),
];

fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() >= 2 && args[1] == "--bench" {
        bench();
        return;
    }
    if args.len() == 4 && (args[1] == "--render" || args[1] == "--wire") {
        let mut engine =
            Engine::new(&std::fs::read(&args[2]).expect("Input file")).expect("Read theme");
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
    for bytes in SCENES {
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
