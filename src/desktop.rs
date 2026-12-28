use crate::{data, metrics, output, panel, Engine, SCENES};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Deserialize;
use serde_json::json;
use std::{
    borrow::Cow,
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Window, WindowBuilder},
};
use wry::{WebContext, WebView, WebViewBuilder};

#[derive(Deserialize, Debug)]
#[serde(tag = "cmd", rename_all = "camelCase")]
enum Cmd {
    Scene {
        id: usize,
    },
    Import {
        file: String,
    },
    Scan,
    Inspect {
        enabled: bool,
    },
    Layout {
        slots: metrics::Slots,
    },
    #[serde(skip)]
    Complete(output::Reply),
    Brightness {
        value: u8,
    },
    Rate {
        ms: u64,
    },
    Flip,
    Once,
    Start,
    Stop,
    Minimize,
    Visible {
        value: bool,
    },
    Quit,
}
enum Notify {
    Update,
    Minimize,
}
#[derive(Default)]
struct Preview {
    state: Vec<u8>,
    frame: Arc<Vec<u8>>,
}
type Shared = Arc<Mutex<Preview>>;

fn profile() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("CJGUN/Display/layout.json"))
}
fn read_slots() -> Option<metrics::Slots> {
    let path = profile()?;
    if std::fs::metadata(&path).ok()?.len() > 2048 {
        return None;
    }
    let slots = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    metrics::valid(&slots).then_some(slots)
}
fn save_slots(slots: &metrics::Slots) -> std::io::Result<()> {
    let path = profile().ok_or(std::io::ErrorKind::NotFound)?;
    std::fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temp, serde_json::to_vec(slots)?)?;
    std::fs::rename(temp, path)
}
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Idle,
    Once,
    Live,
    Stopping,
}
fn worker(rx: Receiver<Cmd>, events: EventLoopProxy<Notify>, shared: Shared, tx: SyncSender<Cmd>) {
    let output = output::spawn(move |reply| tx.send(Cmd::Complete(reply)).is_ok());
    let mut system = data::System::default();
    let mut current = 2usize;
    let mut slots = read_slots().unwrap_or_else(metrics::defaults);
    let mut engine = Engine::new(SCENES[current]).unwrap();
    let (mut flip, mut interval, mut brightness) = (false, 1000u64, 40u8);
    let (mut visible, mut inspect) = (true, false);
    let (mut vendor, mut count) = (panel::vendor_running(), panel::count().ok());
    let (mut mode, mut busy, mut opening) = (Mode::Idle, false, false);
    let (mut pending_frame, mut tune) = (false, false);
    let mut sequence = 0u64;
    let mut sent = 0u64;
    let mut note = String::new();
    let mut next = Instant::now();
    let mut prefer_jpeg = false;
    let mut encode_us = 0u128;
    let mut transfer_ms = None;
    let mut latest = json!({});
    let mut sample_us = 0u128;
    let mut sample = 0u64;

    loop {
        let mut force = false;
        let mut imported = None;
        let active = visible || mode == Mode::Live;
        let wait = if active {
            next.saturating_duration_since(Instant::now())
        } else {
            Duration::from_secs(3600)
        };
        match rx.recv_timeout(wait) {
            Err(RecvTimeoutError::Disconnected) | Ok(Cmd::Quit) => break,
            Err(RecvTimeoutError::Timeout) if !active => continue,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(cmd) => {
                if !matches!(
                    cmd,
                    Cmd::Complete(_) | Cmd::Visible { .. } | Cmd::Inspect { .. }
                ) {
                    note.clear();
                }
                match cmd {
                    Cmd::Complete(result) => {
                        busy = false;
                        match result {
                            Ok((frame, ms, closed)) => {
                                if frame {
                                    sent += 1;
                                    transfer_ms = Some(ms)
                                }
                                if mode == Mode::Once {
                                    mode = Mode::Idle;
                                    note = "Панель подтвердила приём кадра".into()
                                } else if mode == Mode::Stopping && closed {
                                    mode = Mode::Idle;
                                    note = "USB освобождён".into()
                                }
                            }
                            Err(e) => {
                                mode = Mode::Idle;
                                note = e;
                                count = panel::count().ok()
                            }
                        }
                    }
                    Cmd::Visible { value } => {
                        visible = value;
                        if !visible {
                            inspect = false;
                            continue;
                        }
                        next = Instant::now();
                    }
                    Cmd::Inspect { enabled } => {
                        if inspect != enabled {
                            inspect = enabled;
                            next = Instant::now();
                        }
                    }
                    Cmd::Layout { slots: ids } if metrics::valid(&ids) && mode == Mode::Idle => {
                        slots = ids;
                        note = if save_slots(&slots).is_ok() {
                            "Раскладка сохранена"
                        } else {
                            "Не удалось сохранить раскладку на диске"
                        }
                        .into();
                        imported = Some((3, Engine::new(SCENES[3])));
                    }
                    Cmd::Scan => {
                        vendor = panel::vendor_running();
                        count = panel::count().ok();
                    }
                    Cmd::Scene { id } if mode != Mode::Once => {
                        if let Some(b) = SCENES.get(id) {
                            if id != current {
                                imported = Some((id, Engine::new(b)));
                            }
                        }
                    }
                    Cmd::Import { file } if mode == Mode::Idle => {
                        let parsed = STANDARD
                            .decode(file)
                            .map_err(|_| "Файл повреждён".to_owned())
                            .and_then(|b| Engine::new(&b));
                        imported = Some((4, parsed));
                    }
                    Cmd::Rate { ms } => {
                        if matches!(ms, 250 | 500 | 1000 | 2000 | 5000) {
                            interval = ms;
                            next = Instant::now();
                        }
                    }
                    Cmd::Brightness { value } => {
                        brightness = value.clamp(1, 100);
                        if mode == Mode::Live {
                            tune = true
                        }
                    }
                    Cmd::Flip => {
                        flip = !flip;
                        force = true
                    }
                    Cmd::Once | Cmd::Start if mode == Mode::Idle && !busy => {
                        vendor = panel::vendor_running();
                        count = panel::count().ok();
                        if vendor {
                            note = "Сначала закройте TURZX".into()
                        } else if count != Some(1) {
                            note = "Подключите одну панель TURZX".into()
                        } else {
                            mode = if matches!(cmd, Cmd::Once) {
                                Mode::Once
                            } else {
                                Mode::Live
                            };
                            opening = true;
                            force = true;
                            tune = true;
                        }
                    }
                    Cmd::Stop if mode == Mode::Live => {
                        mode = Mode::Stopping;
                    }
                    _ => {}
                }
            }
        }
        if let Some((id, result)) = imported {
            match result {
                Ok(e) => {
                    current = id;
                    engine = e;
                    prefer_jpeg = false;
                    force = true
                }
                Err(e) => note = e,
            }
        }
        if force || ((visible || mode == Mode::Live) && Instant::now() >= next) {
            let at = Instant::now();

            let wants = |prefix: &str| {
                engine
                    .theme
                    .widgets
                    .iter()
                    .any(|w| w.sensor.starts_with(prefix))
            };
            let dashboard = current == 3 || wants("SLOT_") || wants("CAP_");
            let needs = |prefix: &str| {
                wants(prefix) || (dashboard && slots.iter().any(|s| s.starts_with(prefix)))
            };
            let detail = inspect || dashboard || current == 4;
            let network = visible || needs("NET") || needs("DOWN") || needs("UPSPEED");
            let host = visible || network || detail || needs("CPU") || needs("RAM");
            latest = system.capture(
                visible || needs("GPU"),
                host,
                network,
                detail,
                inspect || needs("DISK"),
                inspect || needs("GPURX") || needs("GPUTX"),
            );
            data::clock(&mut latest, engine.theme.seconds);
            if detail {
                metrics::attach(&mut latest, &slots)
            }
            sample += 1;
            sample_us = at.elapsed().as_micros();
            let start = Instant::now();
            if (!inspect || mode != Mode::Idle || force) && (engine.update(&latest) || force) {
                engine.prepare(flip);
                match engine.packet(&mut prefer_jpeg) {
                    Ok(frame) => {
                        shared.lock().unwrap().frame = Arc::new(frame);
                        sequence += 1;
                        if mode == Mode::Live || opening {
                            pending_frame = true;
                        }
                    }
                    Err(e) => {
                        note = e;
                        if opening {
                            mode = Mode::Idle;
                            opening = false;
                        } else if mode == Mode::Live {
                            mode = Mode::Stopping
                        }
                    }
                }
                encode_us = start.elapsed().as_micros();
            }
            next = (at + Duration::from_millis(interval))
                .max(Instant::now() + Duration::from_millis(5));
        }
        if mode == Mode::Idle {
            pending_frame = false;
            tune = false;
            opening = false;
        }
        if !busy && (pending_frame || tune || mode == Mode::Stopping) {
            let job = output::Transfer {
                open: opening,
                once: mode == Mode::Once,
                close: mode == Mode::Stopping,
                brightness: tune.then_some(brightness),
                frame: pending_frame.then(|| shared.lock().unwrap().frame.clone()),
            };
            if output.send(job).is_err() {
                break;
            }
            busy = true;
            pending_frame = false;
            opening = false;
            tune = false;
        }
        if !visible {
            continue;
        }
        let size = shared.lock().unwrap().frame.len();
        let state = json!({"name":engine.theme.name,"w":engine.theme.width,"h":engine.theme.height,
            "seq":sequence,"scene":current,"ms":interval,"brightness":brightness,"flip":flip,
            "count":count,"vendor":vendor,"live":mode==Mode::Live,"sent":sent,"note":note,
            "pending":mode==Mode::Once||mode==Mode::Stopping,"busy":busy,"sample":sample,"sampleUs":sample_us,
            "slots":slots,"bytes":size,"format":if prefer_jpeg{"JPEG"}else{"PNG"},"us":encode_us,
            "transfer":transfer_ms,"data":latest});
        let bytes = serde_json::to_vec(&state).unwrap();
        shared.lock().unwrap().state = bytes;
        if events.send_event(Notify::Update).is_err() {
            break;
        }
    }
}
fn open(
    window: &Window,
    profile: PathBuf,
    shared: Shared,
    tx: SyncSender<Cmd>,
    proxy: EventLoopProxy<Notify>,
) -> (WebView, WebContext) {
    let mut ctx = WebContext::new(Some(profile));
    let web=WebViewBuilder::with_web_context(&mut ctx)
        .with_custom_protocol("display".into(),move |_,req|{
            let (mut status,mut mime,mut body)=(200,"text/html; charset=utf-8",Cow::<[u8]>::Borrowed(include_bytes!("../ui/index.html")));
            match req.uri().path(){
                "/"=>{}
                "/ui.css"=>{mime="text/css";body=Cow::Borrowed(include_bytes!("../ui/ui.css"));}
                "/app.js"=>{mime="text/javascript; charset=utf-8";body=Cow::Borrowed(include_bytes!("../ui/app.js"));}
                "/RussoOne.ttf"=>{mime="font/ttf";body=Cow::Borrowed(include_bytes!("../ui/RussoOne.ttf"));}
                "/state"=>{mime="application/json";let data=shared.lock().unwrap().state.clone();body=Cow::Owned(if data.is_empty(){b"{}".to_vec()}else{data})}
                "/frame"=>{let v=shared.lock().unwrap();mime=if v.frame.first()==Some(&255){"image/jpeg"}else{"image/png"};let f=v.frame.clone();drop(v);body=Cow::Owned(f.as_ref().clone());}
                _=>{status=404;body=Cow::Borrowed(b"");}
            }
            wry::http::Response::builder().status(status)
                .header("Content-Type",mime).header("Cache-Control","no-store")
                .header("X-Content-Type-Options","nosniff")
                .header("Content-Security-Policy","default-src 'self'; style-src 'self' 'unsafe-inline'; object-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'")
                .body(body).unwrap()
        })
        .with_url("display://localhost/").with_background_color((12,15,20,255))
        .with_new_window_req_handler(|_|false)
        .with_navigation_handler(|s|matches!(s.as_str(),"http://display.localhost/"|"display://localhost/"|"about:blank"))
        .with_ipc_handler(move|req|{
            if !matches!(req.uri().host(),Some("display.localhost")|Some("localhost")) || req.body().len()>8_400_000{return}
            if let Ok(cmd)=serde_json::from_str::<Cmd>(req.body()){
                match cmd {
                    Cmd::Minimize=>{let _=proxy.send_event(Notify::Minimize);}
                    Cmd::Visible{..}|Cmd::Quit|Cmd::Complete(_)=>{}
                    _=>{let _=tx.try_send(cmd);}
                }
            }
        }).build(window).expect("WebView2");
    (web, ctx)
}
pub fn run() {
    let events = EventLoopBuilder::<Notify>::with_user_event().build();
    let area = events
        .primary_monitor()
        .map(|m| m.size().to_logical::<f64>(m.scale_factor()))
        .unwrap_or(tao::dpi::LogicalSize::new(1360., 800.));
    let window = WindowBuilder::new()
        .with_title("CJGUN Display   /   0.1.0 alpha 4")
        .with_theme(Some(tao::window::Theme::Dark))
        .with_inner_size(tao::dpi::LogicalSize::new(
            (area.width - 56.).clamp(780., 1220.),
            (area.height - 100.).clamp(540., 800.),
        ))
        .with_min_inner_size(tao::dpi::LogicalSize::new(780., 540.))
        .build(&events)
        .unwrap();
    let dir = PathBuf::from(
        std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| std::env::temp_dir().into_os_string()),
    )
    .join("CJGUN/Display/WebView4");
    let (tx, rx) = mpsc::sync_channel(12);
    let state = Shared::default();
    let proxy = events.create_proxy();
    let make = {
        let proxy = proxy.clone();
        let tx = tx.clone();
        let state = state.clone();
        move |win: &Window| open(win, dir.clone(), state.clone(), tx.clone(), proxy.clone())
    };
    let mut browser = Some(make(&window));
    let feedback = tx.clone();
    std::thread::spawn(move || worker(rx, proxy, state, feedback));
    events.run(move |e, _, flow| {
        *flow = ControlFlow::Wait;
        match e {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                let _ = tx.try_send(Cmd::Quit);
                *flow = ControlFlow::Exit;
            }
            Event::UserEvent(Notify::Minimize) => window.set_minimized(true),
            Event::UserEvent(Notify::Update) => {
                if let Some((web, _)) = &browser {
                    let _ = web.evaluate_script("window.refresh?.()");
                }
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_) | WindowEvent::Focused(_),
                ..
            } => {
                if window.is_minimized() {
                    if browser.take().is_some() {
                        let _ = tx.try_send(Cmd::Visible { value: false });
                    }
                } else if browser.is_none() {
                    browser = Some(make(&window));
                    let _ = tx.try_send(Cmd::Visible { value: true });
                }
            }
            _ => {}
        }
    })
}
