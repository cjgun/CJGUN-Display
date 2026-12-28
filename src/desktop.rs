use crate::{
    data,
    panel::{self, Panel},
    Engine, SCENES,
};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::Deserialize;
use serde_json::{json, Value};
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
    Scene { id: usize },
    Import { file: String },
    Scan,
    Brightness { value: u8 },
    Rate { ms: u64 },
    Flip,
    Once,
    Start,
    Stop,
    Minimize,
    Visible { value: bool },
    Quit,
}
enum Notify {
    Update,
    Minimize,
}
#[derive(Default)]
struct Preview {
    state: Value,
    frame: Vec<u8>,
}
type Shared = Arc<Mutex<Preview>>;

fn worker(rx: Receiver<Cmd>, events: EventLoopProxy<Notify>, shared: Shared) {
    let mut system = data::System::default();
    let mut current = 2usize; // Пульсар, 480 x 1920
    let mut engine = Engine::new(SCENES[current]).unwrap();
    let (mut flip, mut interval, mut brightness) = (false, 1000u64, 40u8);
    let mut visible = true;
    let (mut vendor, mut count) = (panel::vendor_running(), panel::count().ok());
    let mut stream: Option<Panel> = None;
    let mut sequence = 0u64;
    let mut sent = 0u64;
    let mut note = String::new();
    let mut next = Instant::now();
    let mut prefer_jpeg = false;
    let mut encode_us = 0u128;
    let mut transfer_ms = None;
    let mut latest = json!({});
    loop {
        let mut force = false;
        let mut connect = false;
        let mut once = false;
        let mut tune = false;
        let mut imported = None;
        let wait = if visible || stream.is_some() {
            next.saturating_duration_since(Instant::now())
        } else {
            Duration::from_secs(3600)
        };
        match rx.recv_timeout(wait) {
            Err(RecvTimeoutError::Disconnected) | Ok(Cmd::Quit) => break,
            Err(RecvTimeoutError::Timeout) if !visible && stream.is_none() => continue,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(cmd) => {
                note.clear();
                match cmd {
                    Cmd::Visible { value } => {
                        visible = value;
                        if !visible {
                            continue;
                        }
                    }
                    Cmd::Scan => {
                        vendor = panel::vendor_running();
                        count = panel::count().ok();
                    }
                    Cmd::Scene { id } => {
                        if let Some(b) = SCENES.get(id) {
                            imported = Some((id, Engine::new(b)));
                        }
                    }
                    Cmd::Import { file } => {
                        let parsed = STANDARD
                            .decode(file)
                            .map_err(|_| "Файл повреждён".to_owned())
                            .and_then(|b| Engine::new(&b));
                        imported = Some((3, parsed));
                    }
                    Cmd::Rate { ms } => {
                        if matches!(ms, 500 | 1000 | 2000 | 5000) {
                            interval = ms;
                            next = Instant::now();
                        }
                    }
                    Cmd::Brightness { value } => {
                        brightness = value.clamp(1, 100);
                        tune = true
                    }
                    Cmd::Flip => {
                        flip = !flip;
                        force = true
                    }
                    Cmd::Once | Cmd::Start if stream.is_none() => {
                        once = matches!(cmd, Cmd::Once);
                        connect = true;
                        vendor = panel::vendor_running();
                        count = panel::count().ok();
                    }
                    Cmd::Stop => {
                        stream = None;
                        note = "USB освобождён".into();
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
        if connect {
            if vendor {
                note = "Сначала закройте TURZX. Программа не остановит её автоматически.".into()
            } else {
                match Panel::open() {
                    Ok(p) => {
                        stream = Some(p);
                        force = true;
                        tune = true;
                    }
                    Err(e) => {
                        note = e;
                        count = panel::count().ok()
                    }
                }
            }
        }
        if force || Instant::now() >= next {
            let wants = |prefix: &str| {
                engine
                    .theme
                    .widgets
                    .iter()
                    .any(|w| w.sensor.starts_with(prefix))
            };
            let host = wants("CPU") || wants("RAM") || wants("DOWN") || wants("UP");
            latest = system.read(wants("GPU"), host);
            data::clock(&mut latest, engine.theme.seconds);
            let start = Instant::now();
            let changed = engine.update(&latest);
            if changed || force {
                engine.prepare(flip);
                let res = engine.packet(&mut prefer_jpeg);
                match res {
                    Ok(frame) => {
                        shared.lock().unwrap().frame = frame;
                        sequence += 1;
                    }
                    Err(e) => {
                        note = e;
                        stream = None;
                    }
                }
                encode_us = start.elapsed().as_micros();
            }
            if let Some(p) = stream.as_mut() {
                if changed || force || tune {
                    let t = Instant::now();
                    let frame = shared.lock().unwrap().frame.clone();
                    let result = (if tune {
                        p.brightness(brightness)
                    } else {
                        Ok(())
                    })
                    .and_then(|_| {
                        if changed || force {
                            p.image(&frame)
                        } else {
                            Ok(())
                        }
                    });
                    match result {
                        Ok(()) => {
                            transfer_ms = Some(t.elapsed().as_millis());
                            if changed || force {
                                sent += 1
                            }
                            if once {
                                note = "Панель подтвердила приём кадра".into();
                                stream = None;
                            }
                        }
                        Err(e) => {
                            note = e;
                            stream = None;
                            count = panel::count().ok()
                        }
                    }
                }
            }
            next = Instant::now() + Duration::from_millis(interval);
        } else if tune {
            if let Some(p) = stream.as_mut() {
                if let Err(e) = p.brightness(brightness) {
                    note = e;
                    stream = None;
                }
            }
        }
        let mut view = shared.lock().unwrap();
        let size = view.frame.len();
        view.state = json!({"name":engine.theme.name,"w":engine.theme.width,"h":engine.theme.height,
            "seq":sequence,"scene":current,"ms":interval,"brightness":brightness,"flip":flip,
            "count":count,"vendor":vendor,"live":stream.is_some(),"sent":sent,"note":note,
            "bytes":size,"format":if prefer_jpeg{"JPEG"}else{"PNG"},"us":encode_us,
            "transfer":transfer_ms,"data":latest});
        drop(view);
        if visible && events.send_event(Notify::Update).is_err() {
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
                "/state"=>{mime="application/json";body=Cow::Owned(serde_json::to_vec(&shared.lock().unwrap().state).unwrap())}
                "/frame"=>{let v=shared.lock().unwrap();mime=if v.frame.first()==Some(&255){"image/jpeg"}else{"image/png"};body=Cow::Owned(v.frame.clone());}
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
                    Cmd::Visible{..}|Cmd::Quit=>{}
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
        .with_title("CJGUN Display   /   0.1.0 alpha 3")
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
    .join("CJGUN/Display/WebView");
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
    std::thread::spawn(move || worker(rx, proxy, state));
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
