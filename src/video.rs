// Offscreen panel frames. The physical buffer always has the native orientation.
// No adapter, driver, capture of the desktop or enumeration of user windows.
pub const WIDTH: usize = 480;
pub const HEIGHT: usize = 1920;
pub const BYTES: usize = WIDTH * HEIGHT * 3 / 2;
pub const FRAMES: usize = 60;

// BT.601 full range for the panel decoder. Average chroma over each 2x2 cell before rounding.
// Write into the encoder's existing buffer to avoid allocating a second frame.
pub fn nv12(src: &[u8], dst: &mut [u8], width: usize) {
    assert!(
        width > 0
            && width % 2 == 0
            && src.len() % (8 * width) == 0
            && src.len() / 8 * 3 == dst.len()
    );
    let (y, uv) = dst.split_at_mut(src.len() / 4);
    for ((rows, luma), chroma) in src
        .chunks_exact(8 * width)
        .zip(y.chunks_exact_mut(2 * width))
        .zip(uv.chunks_exact_mut(width))
    {
        let (row0, row1) = rows.split_at(width * 4);
        let (y0, y1) = luma.split_at_mut(width);
        for col in 0..width / 2 {
            let mut r = 0;
            let mut g = 0;
            let mut b = 0;
            for (row, line) in [(row0, &mut *y0), (row1, &mut *y1)] {
                for x in [2 * col, 2 * col + 1] {
                    let p = &row[4 * x..][..3];
                    let (red, green, blue) = (p[0] as i32, p[1] as i32, p[2] as i32);
                    line[x] = ((77 * red + 150 * green + 29 * blue + 128) >> 8) as u8;
                    r += red;
                    g += green;
                    b += blue;
                }
            }
            chroma[2 * col] =
                (128 + ((-43 * r - 85 * g + 128 * b + 512) >> 10)).clamp(0, 255) as u8;
            chroma[2 * col + 1] =
                (128 + ((128 * r - 107 * g - 21 * b + 512) >> 10)).clamp(0, 255) as u8;
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Trial {
    pub name: String,
    pub hardware: bool,
    pub frames: usize,
    pub bytes: usize,
    pub elapsed_ms: f64,
    pub first_ms: f64,
    pub cpu_ms: f64,
    pub p95_ms: f64,
}
impl Trial {
    // Allow headroom for the USB thread. Never choose by GPU model.
    pub fn rate(&self) -> Option<u32> {
        if self.frames != FRAMES || self.bytes == 0 || self.elapsed_ms <= 0.0 {
            return None;
        }
        [30, 20, 15, 10].into_iter().find(|rate| {
            let period = 1000.0 / *rate as f64;
            self.elapsed_ms / FRAMES as f64 <= period * 0.8
                && self.p95_ms <= period * 2.0
                && self.cpu_ms / FRAMES as f64 <= period * 0.65
        })
    }
}
pub fn choose(trials: &[Trial]) -> Option<(&Trial, u32)> {
    trials
        .iter()
        .filter_map(|t| t.rate().map(|r| (t, r)))
        .max_by(|(a, ar), (b, br)| {
            ar.cmp(br)
                .then(a.hardware.cmp(&b.hardware))
                .then(b.cpu_ms.total_cmp(&a.cpu_ms))
                .then(b.p95_ms.total_cmp(&a.p95_ms))
        })
}

#[test]
fn nv12_levels_and_subsampling() {
    let mut out = [0; 6];
    for (rgba, expected) in [
        ([0, 0, 0, 255], [0, 0, 0, 0, 128, 128]),
        ([255, 255, 255, 255], [255, 255, 255, 255, 128, 128]),
        ([255, 0, 0, 255], [77, 77, 77, 77, 85, 255]),
        ([0, 0, 255, 255], [29, 29, 29, 29, 255, 107]),
    ] {
        nv12(&rgba.repeat(4), &mut out, 2);
        assert_eq!(out, expected);
    }
    nv12(
        &[
            255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255, 255, 0, 0, 255,
        ],
        &mut out,
        2,
    );
    assert_eq!(out, [77, 29, 29, 77, 170, 181]);
}
#[test]
fn fallback_by_actual_cost() {
    let mut cpu = Trial {
        name: "Software".into(),
        hardware: false,
        frames: FRAMES,
        bytes: 1024,
        elapsed_ms: 600.,
        first_ms: 12.,
        cpu_ms: 800.,
        p95_ms: 25.,
    };
    let mut hw = Trial {
        hardware: true,
        name: "Any driver".into(),
        ..cpu.clone()
    };
    assert!(choose(&[cpu.clone(), hw.clone()]).unwrap().0.hardware);
    hw.frames -= 1;
    assert!(!choose(&[cpu.clone(), hw.clone()]).unwrap().0.hardware);
    hw.frames = FRAMES;
    hw.p95_ms = 182.;
    assert_eq!(choose(&[cpu.clone(), hw]).unwrap().1, 30);
    cpu.cpu_ms = 2300.;
    assert_eq!(cpu.rate(), Some(15));
    cpu.cpu_ms = 4700.;
    assert!(choose(&[cpu]).is_none());
    assert!(choose(&[]).is_none());
}

#[test]
fn full_native_frame() {
    let src = [0, 0, 0, 255].repeat(WIDTH * HEIGHT);
    let mut dst = vec![0; BYTES];
    nv12(&src, &mut dst, WIDTH);
    assert!(dst[..WIDTH * HEIGHT].iter().all(|&y| y == 0));
    assert!(dst[WIDTH * HEIGHT..].iter().all(|&c| c == 128));
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "requires Intel renderD128, ffmpeg h264_vaapi and ffprobe"]
fn intel_vaapi() {
    use std::{
        io::Write,
        process::{Command, Stdio},
        time::Instant,
    };
    let read = |key| {
        std::fs::read_to_string(format!("/sys/class/drm/renderD128/device/{key}"))
            .unwrap()
            .trim()
            .to_owned()
    };
    assert_eq!(read("vendor"), "0x8086");
    let mut scene = crate::Engine::new(crate::builtin(0, false).unwrap()).unwrap();
    let ink = scene.foreground(0);
    let mut buffer = vec![0u8; BYTES];
    let start = Instant::now();
    // Decode in a separate process. Pipe the stream directly, with no files on disk.
    let mut encoder = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-vaapi_device",
            "/dev/dri/renderD128",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "nv12",
            "-video_size",
            "480x1920",
            "-framerate",
            "30",
            "-i",
            "pipe:0",
            "-an",
            "-vf",
            "hwupload",
            "-c:v",
            "h264_vaapi",
            "-profile:v",
            "constrained_baseline",
            "-b:v",
            "4M",
            "-bf",
            "0",
            "-g",
            "30",
            "-f",
            "h264",
            "pipe:1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let check = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-count_frames",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=codec_name,width,height,nb_read_frames",
            "-of",
            "csv=p=0",
            "pipe:0",
        ])
        .stdin(encoder.stdout.take().unwrap())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = encoder.stdin.take().unwrap();
    for frame in 0..120 {
        let mut sample = crate::data::sample(frame / 8);
        sample["time"] = serde_json::json!(format!("12:42:{:02}", 18 + frame / 30));
        scene.contour(frame as f32 / 30.);
        scene.overlay(&ink);
        scene.paint_sample(&sample, frame % 8 == 0, (frame % 8) as f32 / 8.);
        scene.prepare(false);
        nv12(scene.screen_rgba(), &mut buffer, WIDTH);
        input.write_all(&buffer).unwrap();
    }
    drop(input);
    assert!(encoder.wait().unwrap().success());
    let result = check.wait_with_output().unwrap();
    assert!(
        result.status.success() && result.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stream = String::from_utf8(result.stdout).unwrap();
    assert_eq!(stream.trim(), "h264,480,1920,120");
    println!(
        "Intel {} {} elapsed={:?}",
        read("device"),
        stream.trim(),
        start.elapsed()
    );
}
