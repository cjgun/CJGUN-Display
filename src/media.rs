// Windows-only offline probe. No virtual monitor is installed and USB is never opened.
use crate::{
    selection::{unique, Id, Selection},
    video::{self, Trial, BYTES, FRAMES, HEIGHT, WIDTH},
    Engine, SCENES,
};
use std::{
    io::Write,
    mem::ManuallyDrop,
    ptr,
    time::{Duration, Instant},
};
use windows::{
    core::{Interface, VARIANT},
    Win32::{Graphics::Dxgi::*, Media::MediaFoundation::*, System::Com::*},
};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::Threading::{GetCurrentProcess, GetProcessTimes},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn cpu_ms() -> Result<f64> {
    let mut created = FILETIME::default();
    let mut ended = created;
    let mut kernel = created;
    let mut user = created;
    let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) + t.dwLowDateTime as u64;
    if unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut ended,
            &mut kernel,
            &mut user,
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok((ticks(user) + ticks(kernel)) as f64 / 10000.)
}
unsafe fn encoders(hw: bool) -> Result<Vec<(Id, IMFActivate)>> {
    let mut list = Vec::new();
    if hw {
        if let Ok(dxgi) = CreateDXGIFactory1::<IDXGIFactory1>() {
            let mut index = 0;
            while let Ok(adapter) = dxgi.EnumAdapters1(index) {
                index += 1;
                let Ok(desc) = adapter.GetDesc1() else {
                    continue;
                };
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                let name = String::from_utf16_lossy(
                    &desc.Description[..desc
                        .Description
                        .iter()
                        .position(|v| *v == 0)
                        .unwrap_or(desc.Description.len())],
                );
                let id = desc.AdapterLuid;
                let luid = [id.LowPart.to_le_bytes(), id.HighPart.to_le_bytes()].concat();
                if let Ok(items) = enumerate(true, Some(&luid)) {
                    for mft in items {
                        let encoder = encoder_name(&mft);
                        let identity = Id {
                            adapter: u64::from_le_bytes(luid.as_slice().try_into().unwrap()),
                            vendor: desc.VendorId,
                            device: desc.DeviceId,
                            label: name.clone(),
                            encoder,
                        };
                        list.push((identity, mft));
                    }
                }
            }
        }
    }
    // Older drivers sometimes publish only a non-adapter-specific registration.
    let mut names = std::collections::BTreeSet::new();
    for (_, mft) in &list {
        names.insert(encoder_name(mft));
    }
    if let Ok(items) = enumerate(hw, None) {
        for mft in items {
            if names.insert(encoder_name(&mft)) {
                let encoder = encoder_name(&mft);
                let label = encoder.to_ascii_lowercase();
                let vendor = if !hw {
                    0
                } else if label.contains("nvidia") {
                    0x10de
                } else if label.contains("amd") {
                    0x1002
                } else if label.contains("intel") {
                    0x8086
                } else {
                    0
                };
                list.push((
                    Id {
                        adapter: 0,
                        vendor,
                        device: 0,
                        label: String::new(),
                        encoder,
                    },
                    mft,
                ));
            }
        }
    }
    unique(&mut list);
    Ok(list)
}
unsafe fn encoder_name(act: &IMFActivate) -> String {
    let mut s = [0; 512];
    let _ = act.GetString(&MFT_FRIENDLY_NAME_Attribute, &mut s, None);
    String::from_utf16_lossy(&s[..s.iter().position(|v| *v == 0).unwrap_or(s.len())])
}
unsafe fn enumerate(hw: bool, luid: Option<&[u8]>) -> Result<Vec<IMFActivate>> {
    let ty = MFT_REGISTER_TYPE_INFO {
        guidMajorType: MFMediaType_Video,
        guidSubtype: MFVideoFormat_H264,
    };
    let flags = if hw {
        MFT_ENUM_FLAG_HARDWARE
    } else {
        MFT_ENUM_FLAG_SYNCMFT
    };
    let mut items = ptr::null_mut();
    let mut count = 0;
    if let Some(id) = luid {
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 1)?;
        let attrs = attrs.ok_or("no attributes")?;
        attrs.SetBlob(&MFT_ENUM_ADAPTER_LUID, id)?;
        MFTEnum2(
            MFT_CATEGORY_VIDEO_ENCODER,
            flags,
            None,
            Some(&ty),
            &attrs,
            &mut items,
            &mut count,
        )?;
    } else {
        MFTEnumEx(
            MFT_CATEGORY_VIDEO_ENCODER,
            flags,
            None,
            Some(&ty),
            &mut items,
            &mut count,
        )?;
    }
    let mut found = Vec::new();
    if !items.is_null() {
        for n in 0..count as usize {
            if let Some(encoder) = items.add(n).read() {
                found.push(encoder)
            }
        }
        CoTaskMemFree(Some(items.cast()));
    }
    Ok(found)
}
unsafe fn format(output: bool, fps: u32) -> Result<IMFMediaType> {
    sized_format(output, fps, WIDTH, HEIGHT)
}
unsafe fn sized_format(
    output: bool,
    fps: u32,
    width: usize,
    height: usize,
) -> Result<IMFMediaType> {
    let media = MFCreateMediaType()?;
    media.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_0_255.0 as _)?;
    media.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
    media.SetUINT64(&MF_MT_FRAME_SIZE, ((width as u64) << 32) | height as u64)?;
    media.SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1)?;
    media.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1 << 32) | 1)?;
    media.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as _)?;
    if output {
        media.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
        media.SetUINT32(&MF_MT_AVG_BITRATE, 4_000_000)?;
        media.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_Base.0 as _)?;
    } else {
        media.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        media.SetUINT32(&MF_MT_DEFAULT_STRIDE, width as _)?;
        media.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT601.0 as _)?;
    }
    Ok(media)
}
unsafe fn input(frame: usize, engine: &mut Engine, alignment: u32) -> Result<IMFSample> {
    let mut data = crate::data::sample(frame);
    data["time"] = serde_json::json!(format!("12:42:{:02}", 18 + frame / 30));
    data["date"] = serde_json::json!("28.12.2026");
    data["day"] = serde_json::json!("ПОНЕДЕЛЬНИК");
    engine.update(&data);
    engine.prepare(false);
    make_sample(frame, engine, alignment, 30)
}
unsafe fn make_sample(
    frame: usize,
    engine: &Engine,
    alignment: u32,
    fps: u32,
) -> Result<IMFSample> {
    raw_sample(frame, engine.screen_rgba(), WIDTH, alignment, fps)
}
unsafe fn raw_sample(
    frame: usize,
    rgba: &[u8],
    width: usize,
    alignment: u32,
    fps: u32,
) -> Result<IMFSample> {
    let sample = MFCreateSample()?;
    let buf = MFCreateAlignedMemoryBuffer(BYTES as u32, alignment)?;
    let mut p = ptr::null_mut();
    buf.Lock(&mut p, None, None)?;
    // The newly allocated MF buffer is exclusively locked for BYTES bytes.
    video::nv12(rgba, std::slice::from_raw_parts_mut(p, BYTES), width);
    buf.Unlock()?;
    buf.SetCurrentLength(BYTES as u32)?;
    sample.AddBuffer(&buf)?;
    let time = |f: usize| f as i64 * 10_000_000 / fps as i64;
    sample.SetSampleTime(time(frame))?;
    sample.SetSampleDuration(time(frame + 1) - time(frame))?;
    Ok(sample)
}

unsafe fn output(mft: &IMFTransform, id: u32, bytes: &mut Vec<u8>) -> Result<bool> {
    let info = mft.GetOutputStreamInfo(id)?;
    let mut packet = MFT_OUTPUT_DATA_BUFFER {
        dwStreamID: id,
        ..Default::default()
    };
    if info.dwFlags
        & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES.0) as u32
        == 0
    {
        let sample = MFCreateSample()?;
        let buf = MFCreateAlignedMemoryBuffer(
            info.cbSize.max(BYTES as u32),
            info.cbAlignment.saturating_sub(1),
        )?;
        sample.AddBuffer(&buf)?;
        packet.pSample = ManuallyDrop::new(Some(sample));
    }
    let status = mft.ProcessOutput(0, std::slice::from_mut(&mut packet), &mut 0);
    // windows-rs models these COM out-parameters as ManuallyDrop.
    let sample = ManuallyDrop::take(&mut packet.pSample);
    drop(ManuallyDrop::take(&mut packet.pEvents));
    if let Err(e) = status {
        if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT {
            return Ok(false);
        }
        return Err(e.into());
    }
    let buf = sample.ok_or("empty output")?.ConvertToContiguousBuffer()?;
    let mut p = ptr::null_mut();
    let mut len = 0;
    buf.Lock(&mut p, None, Some(&mut len))?;
    if len != 0 {
        bytes.extend_from_slice(std::slice::from_raw_parts(p, len as usize));
    }
    buf.Unlock()?;
    if len == 0 {
        return Err("empty packet".into());
    }
    Ok(true)
}
unsafe fn bench(mft: IMFTransform, hardware: bool, name: String) -> Result<(Trial, Vec<u8>)> {
    let (events, i, o, info) = configure(&mft, hardware, 30)?;
    let mut engine = Engine::new(SCENES[3])?;
    let mut bytes = Vec::with_capacity(2_000_000);
    let mut started = Vec::with_capacity(FRAMES);
    let mut latency = Vec::with_capacity(FRAMES);
    mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)
        .map_err(|e| format!("begin {e}"))?;
    mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)
        .map_err(|e| format!("stream {e}"))?;
    let cpu = cpu_ms()?;
    let begin = Instant::now();
    loop {
        if begin.elapsed() > Duration::from_secs(8) {
            return Err("encoder timeout".into());
        }
        let read = if let Some(source) = &events {
            let ev = match source.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                Ok(event) => event,
                Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => {
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            ev.GetStatus()?.ok().map_err(|e| format!("event {e}"))?;
            #[allow(non_upper_case_globals)]
            match MF_EVENT_TYPE(ev.GetType()? as i32) {
                METransformDrainComplete => break,
                METransformHaveOutput => output(&mft, o, &mut bytes)?,
                METransformNeedInput if started.len() < FRAMES => false,
                _ => continue,
            }
        } else if started.is_empty() {
            false
        } else {
            output(&mft, o, &mut bytes)?
        };
        if read {
            let t: &Instant = started.get(latency.len()).ok_or("extra packet")?;
            latency.push(t.elapsed().as_secs_f64() * 1000.);
        } else if started.len() < FRAMES {
            let n = started.len();
            started.push(Instant::now());
            let frame = input(n, &mut engine, info.cbAlignment.saturating_sub(1))?;
            mft.ProcessInput(i, &frame, 0)
                .map_err(|e| format!("input {e}"))?;
            if n + 1 == FRAMES {
                mft.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, i as _)?;
                mft.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0)?;
            }
        } else if events.is_none() {
            break;
        }
    }
    let elapsed_ms = begin.elapsed().as_secs_f64() * 1000.;
    let cpu_ms = cpu_ms()? - cpu;
    mft.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0)?;
    if latency.len() != FRAMES
        || !(bytes.starts_with(&[0, 0, 1]) || bytes.starts_with(&[0, 0, 0, 1]))
    {
        return Err(format!("invalid Annex B stream, {} packets", latency.len()).into());
    }
    let first_ms = latency[0];
    latency.sort_by(f64::total_cmp);
    let p95_ms = latency[(FRAMES * 95).div_ceil(100) - 1];
    let trial = Trial {
        name,
        hardware,
        frames: latency.len(),
        bytes: bytes.len(),
        elapsed_ms,
        first_ms,
        cpu_ms,
        p95_ms,
    };
    Ok((trial, bytes))
}
unsafe fn worker(kind: &str, index: usize, out: Option<&std::ffi::OsStr>) -> Result<()> {
    let hw = kind == "gpu";
    let list = encoders(hw)?;
    let (adapter, act) = list.get(index).ok_or("encoder list changed")?;
    let name = adapter.title();
    let mft = act
        .ActivateObject::<IMFTransform>()
        .map_err(|e| format!("{name} activation {e}"))?;
    let trial = bench(mft, hw, name.clone());
    let _ = act.ShutdownObject();
    let (trial, bytes) = trial.map_err(|e| format!("{name} {e}"))?;
    if let Some(dir) = out {
        let path = std::path::Path::new(dir).join(format!("{kind}-{index}.h264"));
        std::fs::File::create_new(path)?.write_all(&bytes)?;
    }
    println!("{}", serde_json::to_string(&trial)?);
    Ok(())
}

// Driver faults must not block other adapters or the software encoder.
fn isolated(
    kind: &str,
    index: usize,
    out: Option<&std::ffi::OsStr>,
    budget: Duration,
) -> Result<Trial> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.creation_flags(0x08000000);
    cmd.args(["--trial", kind, &index.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = out {
        cmd.arg(dir);
    }
    let mut worker = cmd.spawn()?;
    let deadline = Instant::now() + budget;
    while worker.try_wait()?.is_none() {
        if Instant::now() >= deadline {
            let _ = worker.kill();
            let _ = worker.wait();
            return Err("timeout".into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = worker.wait_with_output()?;
    if !output.status.success() {
        return Err(format!(
            "{} {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}
unsafe fn probe(args: &[std::ffi::OsString]) -> Result<()> {
    if args.len() == 1 {
        println!("CJGUN Video · Проверка кодировщиков. Для управления панелью откройте CJGUN-Display.exe.");
    }
    let mode = args.get(1).and_then(|v| v.to_str()).unwrap_or("auto");
    if mode == "--clip-info" && args.len() == 3 {
        let mut m = crate::movie::Movie::reader(std::path::Path::new(&args[2]), false)?;
        m.seek_frame(0)?;
        println!("{}", serde_json::to_string(&m.info)?);
        return Ok(());
    }
    if mode == "--clip-render" && args.len() == 7 {
        let mut m = crate::movie::Movie::reader(std::path::Path::new(&args[2]), false)?;
        let edit: crate::clip::Edit = serde_json::from_str(args[4].to_str().ok_or("edit")?)?;
        let fps: u32 = args[6].to_str().ok_or("fps")?.parse()?;
        if !edit.valid(m.info.duration) || !matches!(fps, 15 | 30) {
            return Err("range".into());
        }
        let (w, h) = if args[5] == "wide" {
            (HEIGHT, WIDTH)
        } else {
            (WIDTH, HEIGHT)
        };
        let output = std::path::Path::new(&args[3]);
        if output.exists() || output.extension() != Some(std::ffi::OsStr::new("mp4")) {
            return Err("destination".into());
        }
        let writer = MFCreateSinkWriterFromURL(
            &windows::core::HSTRING::from(output.as_os_str()),
            None,
            None,
        )?;
        let index = writer.AddStream(&sized_format(true, fps, w, h)?)?;
        writer.SetInputMediaType(index, &sized_format(false, fps, w, h)?, None)?;
        writer.BeginWriting()?;
        let mut pix = tiny_skia::Pixmap::new(w as _, h as _).unwrap();
        let mut scratch = vec![];
        let count = (edit.seconds() * fps as f64).ceil() as usize;
        for n in 0..count {
            let frame = m.seek_frame(edit.time(n as f64 / fps as f64))?;
            edit.draw(frame, &mut scratch, &mut pix);
            for p in pix.data_mut().chunks_exact_mut(4) {
                p.swap(0, 2)
            }
            writer.WriteSample(index, &raw_sample(n, pix.data(), w, 0, fps)?)?;
            if n % 10 == 0 {
                println!("{}", n * 100 / count)
            }
        }
        writer.Finalize()?;
        return Ok(());
    }
    if mode == "--check-movie" && args.len() == 3 {
        let mut m = crate::movie::Movie::open(std::path::Path::new(&args[2]))?;
        m.frame(0)?;
        return Ok(());
    }
    if mode == "--preview" && args.len() == 2 {
        return preview();
    }
    if mode == "--stream" && args.len() == 4 {
        let side = args[2].to_str().ok_or("missing codec")?;
        if !matches!(side, "gpu" | "cpu" | "nvidia" | "amd" | "intel") {
            return Err("unknown encoder".into());
        }
        let rate: u32 = args[3].to_str().ok_or("missing rate")?.parse()?;
        if !matches!(rate, 15 | 30) {
            return Err("invalid rate".into());
        }
        return live(side, rate);
    }
    if mode == "--trial" && matches!(args.len(), 4 | 5) {
        let kind = args[2].to_str().ok_or("kind")?;
        if !matches!(kind, "gpu" | "cpu") {
            return Err("invalid kind".into());
        }
        return worker(
            kind,
            args[3].to_str().ok_or("index")?.parse()?,
            args.get(4).map(|d| d.as_os_str()),
        );
    }
    if !matches!(mode, "all" | "auto" | "cpu" | "gpu") || args.len() > 3 {
        return Err("Usage: Probe.exe [all|auto|gpu|cpu] [new files in an existing folder]".into());
    }
    let out = args.get(2).map(|d| d.as_os_str());
    let mut results = Vec::new();
    for hw in [true, false] {
        if (mode == "cpu" && hw) || (mode == "gpu" && !hw) {
            continue;
        }
        let kind = if hw { "gpu" } else { "cpu" };
        let devices = match encoders(hw) {
            Ok(list) => list.into_iter().map(|(id, _)| id).collect::<Vec<_>>(),
            Err(e) => {
                eprintln!("enumerate hardware={hw} {e}");
                continue;
            }
        };
        for (index, id) in devices.iter().enumerate() {
            let attempt = || isolated(kind, index, out, Duration::from_secs(12));
            let mut trial = attempt();
            if trial.is_err() && matches!(id.vendor, 0x1002 | 0x8086) {
                if let Some(_hint) = crate::shell::GpuHint::integrated(&std::env::current_exe()?) {
                    trial = attempt().and_then(|t| {
                        if t.name == id.title() {
                            Ok(t)
                        } else {
                            Err("adapter changed during retry".into())
                        }
                    });
                }
            }
            match trial {
                Ok(result) => {
                    println!("{kind}-{index} {}", serde_json::to_string(&result)?);
                    results.push(result)
                }
                Err(e) => {
                    if mode != "auto" {
                        eprintln!("{kind}-{index} unavailable: {e}")
                    } else {
                        println!("{kind}-{index} пропущен. Подробности в режиме all.")
                    }
                }
            }
        }
        if mode == "auto" && video::choose(&results).is_some_and(|(_, fps)| fps == 30) {
            break;
        }
    }
    match video::choose(&results) {
        Some((t, fps)) => println!("candidate={} fps={fps}", t.name),
        None => println!("fallback=Rust PNG/JPEG"),
    }
    Ok(())
}
pub fn run() -> Result<()> {
    let args: Vec<_> = std::env::args_os().collect();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let result = match MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) {
            Ok(()) => {
                let test = probe(&args);
                let _ = MFShutdown();
                test
            }
            Err(e) => Err(e.into()),
        };
        CoUninitialize();
        result
    }
}

unsafe fn configure(
    mft: &IMFTransform,
    hardware: bool,
    fps: u32,
) -> Result<(
    Option<IMFMediaEventGenerator>,
    u32,
    u32,
    MFT_INPUT_STREAM_INFO,
)> {
    let events = if hardware {
        mft.GetAttributes()?
            .SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
        Some(mft.cast::<IMFMediaEventGenerator>()?)
    } else {
        None
    };
    if let Ok(attr) = mft.GetAttributes() {
        let _ = attr.SetUINT32(&MF_LOW_LATENCY, 1);
    }
    if let Ok(api) = mft.cast::<ICodecAPI>() {
        let _ = api.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
        let _ = api.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32));
    }
    let mut ins = [0];
    let mut outs = [0];
    if let Err(e) = mft.GetStreamIDs(&mut ins, &mut outs) {
        if e.code() != windows::Win32::Foundation::E_NOTIMPL {
            return Err(e.into());
        }
    }
    let (i, o) = (ins[0], outs[0]);
    mft.SetOutputType(o, &format(true, fps)?, 0)
        .map_err(|e| format!("output format {e}"))?;
    mft.SetInputType(i, &format(false, fps)?, 0)
        .map_err(|e| format!("input format {e}"))?;
    let mut info = MFT_INPUT_STREAM_INFO::default();
    mft.GetInputStreamInfo(i, &mut info)?;
    Ok((events, i, o, info))
}

// The parent owns USB and timing. There is only one outstanding frame request.
fn unix_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn cache_path(kind: &str) -> Option<String> {
    let mut session = 0;
    if unsafe {
        windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId(
            std::process::id(),
            &mut session,
        )
    } == 0
    {
        return None;
    }
    Some(format!("encoder-{session}-{kind}.json"))
}
fn cached(file: &str, ids: &[Id], kind: &str) -> Option<Selection> {
    let path = crate::settings::directory()?.join(file);
    let bytes = crate::settings::read(&path, 64 * 1024)?;
    let entry: Selection = serde_json::from_slice(&bytes).ok()?;
    entry.valid(unix_time(), ids, kind).then_some(entry)
}
unsafe fn live(kind: &str, wanted: u32) -> Result<()> {
    let hw = kind != "cpu";
    let list = encoders(hw)?;
    let ids: Vec<_> = list.iter().map(|(id, _)| id.clone()).collect();
    let file = cache_path(kind);
    let prior = file.as_ref().and_then(|f| cached(f, &ids, kind));
    if let Some(entry) = prior {
        let (id, act) = &list[entry.selected];
        let attempt = act.ActivateObject::<IMFTransform>();
        if let Ok(mft) = attempt {
            let ready = crate::stream::Ready {
                name: id.title(),
                fps: wanted.min(entry.fps),
                cached: true,
            };
            let mut announced = false;
            let result = encode_live(mft, hw, ready, None, &mut announced);
            let _ = act.ShutdownObject();
            if result.is_err() {
                let _ = crate::settings::save(file.as_ref().unwrap(), b"null");
            }
            if announced {
                return result;
            }
        } else {
            let _ = crate::settings::save(file.as_ref().unwrap(), b"null");
        }
    }
    let mut trials = vec![];
    let mut indices = vec![];
    let started = Instant::now();
    for (index, (id, _)) in list.iter().enumerate() {
        if !id.matches(kind) {
            continue;
        }
        let remaining = Duration::from_millis(4600).saturating_sub(started.elapsed());
        if remaining < Duration::from_millis(200) {
            break;
        }
        if let Ok(t) = isolated(
            if hw { "gpu" } else { "cpu" },
            index,
            None,
            remaining.min(Duration::from_millis(3200)),
        ) {
            if t.name == id.title() {
                trials.push(t);
                indices.push(index);
            }
        }
    }
    let (best, rate) = video::choose(&trials).ok_or("no healthy encoder")?;
    let selected = indices[trials.iter().position(|v| std::ptr::eq(v, best)).unwrap()];
    let (_, act) = &list[selected];
    let mft = act.ActivateObject::<IMFTransform>()?;
    let ready = crate::stream::Ready {
        name: best.name.clone(),
        fps: wanted.min(rate),
        cached: false,
    };
    let save = file.map(|name| {
        (
            name,
            Selection {
                version: env!("CARGO_PKG_VERSION").into(),
                saved: unix_time(),
                available: ids,
                selected,
                fps: rate,
            },
        )
    });
    let result = encode_live(mft, hw, ready, save, &mut false);
    let _ = act.ShutdownObject();
    result
}
unsafe fn encode_live(
    mft: IMFTransform,
    hw: bool,
    ready: crate::stream::Ready,
    save: Option<(String, Selection)>,
    announced: &mut bool,
) -> Result<()> {
    use crate::stream::{read_message, write_message};
    let mut rx = std::io::stdin().lock();
    let mut tx = std::io::stdout().lock();
    let (events, i, o, info) = configure(&mft, hw, ready.fps)?;
    mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
    mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
    write_message(&mut tx, &serde_json::to_vec(&ready)?)?;
    *announced = true;
    let mut animation = Animation::default();
    let mut credits = 0usize;
    let mut frame = 0usize;
    let mut bytes = Vec::with_capacity(crate::stream::BLOCK);
    loop {
        let msg = match read_message(&mut rx) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.into()),
        };
        let e = animation.draw(&msg, frame as f64 / ready.fps as f64)?;
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut submitted = false;
        bytes.clear();
        loop {
            if Instant::now() >= deadline {
                return Err("encoder stalled".into());
            }
            if let Some(source) = &events {
                if credits == 0 || submitted {
                    let event = match source.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                        Ok(event) => event,
                        Err(err) if err.code() == MF_E_NO_EVENTS_AVAILABLE => {
                            std::thread::sleep(Duration::from_millis(1));
                            continue;
                        }
                        Err(err) => return Err(err.into()),
                    };
                    event.GetStatus()?.ok()?;
                    let what = MF_EVENT_TYPE(event.GetType()? as i32);
                    if what == METransformNeedInput {
                        credits += 1;
                    } else if what == METransformHaveOutput && output(&mft, o, &mut bytes)? {
                        break;
                    }
                    continue;
                }
                credits -= 1;
            } else if submitted {
                if output(&mft, o, &mut bytes)? {
                    break;
                }
                return Err("software encoder requires lookahead".into());
            }
            let image = make_sample(frame, e, info.cbAlignment.saturating_sub(1), ready.fps)?;
            mft.ProcessInput(i, &image, 0)?;
            submitted = true;
        }
        if !crate::stream::valid_frame(&bytes, frame == 0) {
            return Err("invalid Annex B packet".into());
        }
        if frame == 0 {
            if let Some((file, entry)) = &save {
                if let Ok(data) = serde_json::to_vec(entry) {
                    let _ = crate::settings::save(file, &data);
                }
            }
        }
        write_message(&mut tx, &bytes)?;
        frame += 1;
    }
    mft.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0)?;
    Ok(())
}

#[derive(Default)]
struct Animation {
    ink: Vec<(u32, [u8; 4])>,
    movie: Option<crate::movie::Movie>,
    movie_start: f64,
    clip: Option<crate::clip::Preview>,
    scaled: Option<tiny_skia::Pixmap>,
    scratch: Vec<u8>,
    engine: Option<Engine>,
    key: Option<(usize, bool, crate::stream::Background, u64)>,
    sample: Option<crate::stream::Snapshot>,
    since: Option<Instant>,
}
impl Animation {
    unsafe fn draw(&mut self, msg: &[u8], seconds: f64) -> Result<&Engine> {
        use crate::stream::Background;
        let fresh = !msg.is_empty();
        if fresh {
            self.sample = Some(serde_json::from_slice(msg)?);
            self.since = Some(Instant::now());
        }
        let (scene, wide, flip, ms, data, black, backdrop) =
            self.sample.as_ref().ok_or("no initial sample")?;
        let key = (
            *scene,
            *wide,
            *backdrop,
            data["_generation"].as_u64().unwrap_or(0),
        );
        let clip = if fresh {
            data.get("_clip")
                .map(|v| serde_json::from_value::<crate::clip::Preview>(v.clone()))
                .transpose()?
        } else {
            self.clip.clone()
        };
        let reopen = clip.as_ref().map(|c| &c.source) != self.clip.as_ref().map(|c| &c.source);
        if clip
            .as_ref()
            .map(|c| (c.edit.start, c.edit.end, c.edit.speed))
            != self
                .clip
                .as_ref()
                .map(|c| (c.edit.start, c.edit.end, c.edit.speed))
        {
            self.movie_start = seconds;
        }
        self.clip = clip;
        if reopen || self.key != Some(key) {
            let mut ink_scene = *scene;
            let mut movie_path = None;
            let next = if *scene == SCENES.len() {
                let root = crate::settings::directory().ok_or("profile")?;
                let slot = serde_json::from_value(data["_package"].clone())
                    .map_err(|_| "bad package slot")?;
                let p = crate::package::Package::installed(&root, slot)?;
                if p.overlay() {
                    ink_scene = 0
                }
                if *backdrop == Background::Bundle {
                    movie_path =
                        Some(p.movie_path(&root, slot.ok_or("package missing")?, *wide)?);
                }
                p.engine(*wide)?
            } else {
                Engine::new(crate::builtin(*scene, *wide).ok_or("unknown scene")?)?
            };
            self.ink = if *backdrop == Background::Theme {
                vec![]
            } else {
                next.foreground(ink_scene)
            };
            if let Some(c) = &self.clip {
                movie_path = Some(c.source.clone());
                self.scaled = tiny_skia::Pixmap::new(next.theme.width as _, next.theme.height as _);
            } else if *backdrop == Background::Movie {
                movie_path = Some(
                    crate::settings::directory()
                        .ok_or("profile")?
                        .join("background.mp4"),
                )
            }
            self.movie = movie_path
                .as_deref()
                .map(|p| crate::movie::Movie::reader(p, self.clip.is_none()))
                .transpose()?;
            self.movie_start = seconds;
            self.engine = Some(next);
            self.key = Some(key);
        }
        let e = self.engine.as_mut().unwrap();
        if fresh {
            e.customize(
                data.get("_design")
                    .map(|v| serde_json::from_value(v.clone()))
                    .transpose()?,
            )?;
        }
        match backdrop {
            Background::Theme => e.background(*scene, *black)?,
            Background::Contour => e.contour(seconds as f32),
            Background::Aurora => e.aurora(seconds as f32),
            Background::Movie | Background::Bundle => {
                if let Some(c) = &self.clip {
                    let t = (seconds - self.movie_start).rem_euclid(c.edit.seconds());
                    let m = self.movie.as_mut().ok_or("clip")?;
                    if !c.edit.valid(m.info.duration) {
                        return Err("range".into());
                    }
                    let out = self.scaled.as_mut().ok_or("canvas")?;
                    c.edit
                        .draw(m.seek_frame(c.edit.time(t))?, &mut self.scratch, out);
                    e.movie(
                        out.data(),
                        out.width() as usize,
                        out.height() as usize,
                        out.width() as i32 * 4,
                    )
                } else {
                    let (rgb, w, h, stride) = self
                        .movie
                        .as_mut()
                        .ok_or("movie missing")?
                        .frame(((seconds - self.movie_start) * 10_000_000.) as i64)?;
                    e.movie(rgb, w, h, stride)
                }
            }
        }
        e.overlay(&self.ink);
        let phase = (self.since.unwrap().elapsed().as_secs_f32() * 1000.
            / (*ms).clamp(100, 500) as f32)
            .min(1.);
        if e.paint_sample(data, fresh, phase) || fresh {
            e.prepare(*flip)
        }
        Ok(e)
    }
}
// Preview shares the panel renderer and decoder but owns neither a USB handle nor a video encoder.
unsafe fn preview() -> Result<()> {
    use crate::stream::{read_message, write_message, Ready};
    let mut input = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
    write_message(
        &mut out,
        &serde_json::to_vec(&Ready {
            name: "preview".into(),
            fps: 30,
            cached: false,
        })?,
    )?;
    let mut animation = Animation::default();
    let start = Instant::now();
    loop {
        let msg = match read_message(&mut input) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let (&full, sample) = msg.split_first().ok_or("missing preview size")?;
        let e = animation.draw(sample, start.elapsed().as_secs_f64())?;
        let bytes = if full == 1 { e.jpeg()? } else { e.thumbnail()? };
        write_message(&mut out, &bytes)?;
    }
}
