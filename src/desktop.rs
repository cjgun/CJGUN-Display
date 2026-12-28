use crate::stream::{Options, OutputMode};
use crate::studio::{self, Cycle, Design, Studio};
use crate::{data, metrics, output, panel, Engine, SCENES};
use crate::{
    package::{self, Package},
    stream::Background,
};
use crate::{
    recovery::{Mode, Recovery},
    settings::{self, Settings},
    shell,
};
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
use tao::platform::windows::WindowExtWindows;
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Window, WindowBuilder},
};
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows};

#[derive(Deserialize, Debug)]
#[serde(tag = "cmd", rename_all = "camelCase")]
enum Cmd {
    Confirming {
        enabled: bool,
    },
    Editing {
        enabled: bool,
    },
    Draft {
        design: Option<Design>,
    },
    SaveDesign {
        key: String,
        design: Design,
    },
    Pin {
        position: usize,
        id: usize,
    },
    Favorite {
        position: usize,
    },
    Cycle {
        cycle: Cycle,
    },
    Scene {
        id: usize,
    },
    Import,
    UseTheme {
        id: usize,
        landscape: bool,
    },
    Export,
    Scan,
    Reconnect,
    Compact {
        enabled: bool,
    },
    ChooseMovie,
    ClipPick,
    ClipPreview {
        edit: Option<crate::clip::Edit>,
    },
    ClipSave {
        key: String,
        design: Design,
        edit: Option<crate::clip::Edit>,
        action: crate::clip_job::Action,
    },
    ClipCancel,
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
    Video {
        options: Options,
    },
    Black {
        enabled: bool,
    },
    Flip,
    Orientation {
        landscape: bool,
    },
    Once,
    Start,
    Stop,
    Minimize,
    Startup {
        enabled: bool,
    },
    Visible {
        value: bool,
    },
    Quit,
}
enum Notify {
    Done,
    Update,
    Minimize,
}
#[derive(Default)]
struct Preview {
    clip: Option<Arc<crate::clip::Preview>>,
    gallery: Arc<Mutex<crate::gallery::Gallery>>,
    sample: Arc<Vec<u8>>,
    draft: Option<Arc<Design>>,
    state: Vec<u8>,
    frame: Arc<Vec<u8>>,
    thumbnail: Arc<Vec<u8>>,
}
type Shared = Arc<Mutex<Preview>>;

fn worker(
    rx: Receiver<Cmd>,
    notify: impl Fn() -> bool,
    shared: Shared,
    tx: SyncSender<Cmd>,
    mut visible: bool,
    owner: isize,
) {
    let output = output::spawn(move |reply| tx.send(Cmd::Complete(reply)).is_ok());
    let gallery = shared.lock().unwrap().gallery.clone();
    let mut picked = (0u64, None::<usize>, String::new());
    let mut system = data::System::default();
    let Settings {
        scene: mut current,
        package: mut slot,
        mut video,
        mut slots,
        mut flip,
        mut compact,
        mut black,
        mut landscape,
        mut interval,
        mut brightness,
    } = settings::directory()
        .map(|dir| Settings::load(&dir))
        .unwrap_or_default();
    let mut book = if current == SCENES.len() {
        settings::directory().and_then(|root| Package::installed(&root, slot).ok())
    } else {
        None
    };
    if let Some(b) = &book {
        if !b.paired() {
            landscape = b.first()
        }
    }
    let mut engine = crate::builtin(current, landscape)
        .and_then(|b| Engine::new(b).ok())
        .or_else(|| book.as_ref()?.engine(landscape).ok())
        .unwrap_or_else(|| {
            book = None;
            current = 2;
            Engine::new(crate::builtin(2, landscape).unwrap()).unwrap()
        });
    if video.background == Background::Bundle
        && (current != SCENES.len() || !book.as_ref().is_some_and(Package::has_video))
    {
        video.background = Background::Theme;
    }
    let mut studio = Studio::load();
    let profile = settings::directory();
    let mut favorites = studio
        .favorites
        .cards(profile.as_deref(), &mut gallery.lock().unwrap());
    let mut pin_event = (0u64, String::new());
    let mut editing = false;
    let mut confirming = false;
    let mut generation = 0u64;
    let mut revision = 0u64;
    let mut key = studio::design_key(current, slot, engine.theme.landscape());
    let mut base = engine
        .design
        .clone()
        .unwrap_or_else(|| Design::from_theme(&engine.theme));
    let _ = engine.customize(
        studio
            .designs
            .get(&key)
            .cloned()
            .or_else(|| (current == SCENES.len()).then(|| base.clone())),
    );
    let mut cycle_at = Instant::now() + Duration::from_secs(studio.cycle.seconds);
    let mut startup = shell::startup();
    let mut inspect = false;
    let mut recovery = Recovery::default();
    let mut resume = false;
    let (mut vendor, mut count) = (panel::vendor_running(), count_models(compact));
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
    let mut source = Arc::new(Vec::new());
    let mut status = output::Status::default();
    let mut beat = Instant::now();
    let mut rate_start = Instant::now();
    let mut rate_count = 0u32;
    let mut rate = 0.0;
    let mut quitting = false;
    let mut preview_due = Instant::now();
    let mut mini = None;
    let mut small = None;
    let mut mini_key = None;
    let mut clip_source: Option<(PathBuf, crate::clip::Info)> = None;
    let mut job: Option<crate::clip_job::Job> = None;
    let mut clip_event = (0u64, String::new());
    let mut clip_id = 0u64;
    let mut has_movie = settings::directory().is_some_and(|p| p.join("background.mp4").is_file());

    loop {
        let mut force = false;
        let mut quiet = false;
        let mut dirty = false;
        let mut imported = None;
        let active = visible || mode == Mode::Live;
        let mut wait = if active {
            next.saturating_duration_since(Instant::now())
        } else {
            Duration::from_secs(3600)
        };
        if mode == Mode::Live && status.fps > 0 && !busy {
            wait = wait.min(beat.saturating_duration_since(Instant::now()));
        }
        if let Some(deadline) = recovery.deadline {
            wait = wait.min(deadline.saturating_duration_since(Instant::now()));
        }
        let rotating = active
            && !editing
            && !confirming
            && matches!(mode, Mode::Idle | Mode::Live)
            && !resume
            && studio.cycle.enabled;
        if rotating {
            wait = wait.min(cycle_at.saturating_duration_since(Instant::now()));
        }
        if job.is_some() {
            wait = wait.min(Duration::from_millis(150))
        }
        let mut requested = None;
        let mut automatic = false;
        let mut favorite_pick = None;
        match rx.recv_timeout(wait) {
            Err(RecvTimeoutError::Disconnected) => break,
            Ok(Cmd::Quit) => {
                quitting = true;
                recovery = Recovery::default();
                if mode == Mode::Idle {
                    break;
                }
                mode = Mode::Stopping;
            }
            Ok(cmd) if quitting && !matches!(cmd, Cmd::Complete(_)) => continue,

            Err(RecvTimeoutError::Timeout) => {
                quiet = true;
            }
            Ok(cmd) => {
                if !matches!(
                    cmd,
                    Cmd::Complete(_)
                        | Cmd::Confirming { .. }
                        | Cmd::Visible { .. }
                        | Cmd::Inspect { .. }
                        | Cmd::Editing { .. }
                        | Cmd::Draft { .. }
                ) {
                    note.clear();
                }
                match cmd {
                    Cmd::Complete(result) => {
                        busy = false;
                        match result {
                            Ok((frame, ms, closed, report)) => {
                                quiet = status.fps > 0
                                    && status.fps == report.fps
                                    && mode == Mode::Live
                                    && status.encoder == report.encoder;
                                if report.fps != status.fps {
                                    rate = 0.;
                                    rate_count = 0;
                                    rate_start = Instant::now();
                                    if report.fps > 0 {
                                        beat = Instant::now()
                                            + Duration::from_secs_f64(1. / report.fps as f64);
                                    }
                                }
                                status = report;
                                if frame && status.fps > 0 {
                                    rate_count += 1;
                                    if rate_start.elapsed() >= Duration::from_secs(1) {
                                        rate =
                                            rate_count as f64 / rate_start.elapsed().as_secs_f64();
                                        rate_start = Instant::now();
                                        rate_count = 0;
                                        quiet = false;
                                    }
                                }
                                if frame {
                                    sent += 1;
                                    if mode == Mode::Live {
                                        recovery.confirmed();
                                        if resume {
                                            vendor = false;
                                            count = Some(1);
                                            note = "Связь с панелью восстановлена".into();
                                            resume = false;
                                        }
                                    }
                                    transfer_ms = Some(ms)
                                }
                                if mode == Mode::Once {
                                    mode = Mode::Idle;
                                    note = if compact {
                                        "Кадр записан в COM-порт"
                                    } else {
                                        "Панель подтвердила приём кадра"
                                    }
                                    .into()
                                } else if mode == Mode::Releasing && closed {
                                    mode = recovery.released(Instant::now());
                                    note = "USB свободен. Повторное подключение через 10 с".into();
                                } else if mode == Mode::Stopping && closed {
                                    mode = Mode::Idle;
                                    note = "USB освобождён".into()
                                }
                            }
                            Err(e) => {
                                status = output::Status::default();
                                mode = recovery.failure(mode, Instant::now());
                                pending_frame = false;
                                tune = false;
                                vendor = panel::vendor_running();
                                note = e;
                                count = count_models(compact)
                            }
                        }
                    }
                    Cmd::Confirming { enabled } => {
                        confirming = enabled;
                        cycle_at = Instant::now() + Duration::from_secs(studio.cycle.seconds);
                    }
                    Cmd::Editing { enabled } => {
                        if !enabled {
                            job = None;
                            clip_source = None;
                            shared.lock().unwrap().clip = None;
                        }
                        editing = enabled && !compact;
                        shared.lock().unwrap().draft = None;
                        cycle_at = Instant::now() + Duration::from_secs(studio.cycle.seconds);
                        next = Instant::now();
                    }
                    Cmd::Draft { design } if editing => {
                        if design.as_ref().is_none_or(|d| d.valid(&engine.theme)) {
                            shared.lock().unwrap().draft = design.map(Arc::new);
                        }
                        continue;
                    }
                    Cmd::SaveDesign {
                        key: target,
                        design,
                    } if editing && !compact => {
                        if target != key || !design.valid(&engine.theme) {
                            note = "Проверьте границы и размеры слоёв".into();
                        } else {
                            let mut changed = studio.clone();
                            if design == base {
                                changed.designs.remove(&key);
                            } else {
                                changed.designs.insert(key.clone(), design);
                            }
                            if changed.save().is_ok() {
                                studio = changed;
                                let _ =
                                    engine.customize(studio.designs.get(&key).cloned().or_else(
                                        || (current == SCENES.len()).then(|| base.clone()),
                                    ));
                                revision += 1;
                                shared.lock().unwrap().draft = None;
                                note = "Слои сохранены".into();
                                force = true;
                            } else {
                                note = "Не удалось сохранить слои".into();
                            }
                        }
                    }
                    Cmd::Pin { position, id } if !compact && !editing && mode == Mode::Idle => {
                        let mut pin = || -> Result<(), String> {
                            let root = profile.as_ref().ok_or("Нет папки профиля")?;
                            let mut changed = studio.clone();
                            let mut g = gallery.lock().unwrap();
                            changed.pin(root, &mut g, position, id, slot, package::video_check)?;
                            changed
                                .save()
                                .map_err(|_| "Не удалось сохранить избранное")?;
                            studio = changed;
                            favorites = studio.favorites.cards(Some(root), &mut g);
                            Ok(())
                        };
                        pin_event.0 += 1;
                        pin_event.1 = pin().err().unwrap_or_default();
                        cycle_at = Instant::now() + Duration::from_secs(studio.cycle.seconds);
                        note = if pin_event.1.is_empty() {
                            "Избранное сохранено".into()
                        } else {
                            pin_event.1.clone()
                        };
                    }
                    Cmd::Favorite { position }
                        if !editing && matches!(mode, Mode::Idle | Mode::Live) && position < 4 =>
                    {
                        cycle_at = Instant::now() + Duration::from_secs(studio.cycle.seconds);
                        favorite_pick = Some(position);
                    }
                    Cmd::Cycle { cycle } if cycle.valid() => {
                        let mut changed = studio.clone();
                        changed.cycle = cycle;
                        if changed.save().is_ok() {
                            studio = changed;
                            cycle_at = Instant::now() + Duration::from_secs(studio.cycle.seconds);
                            note = if studio.cycle.enabled {
                                "Автосмена включена"
                            } else {
                                "Автосмена выключена"
                            }
                            .into();
                        } else {
                            note = "Не удалось сохранить автосмену".into();
                        }
                    }
                    Cmd::Black { enabled }
                        if current < SCENES.len()
                            && !matches!(mode, Mode::Once | Mode::Stopping) =>
                    {
                        dirty = black != enabled;
                        black = enabled;
                        force = dirty;
                    }
                    Cmd::Compact { enabled } if mode == Mode::Idle && !busy => {
                        if enabled && current == SCENES.len() {
                            note = "Сначала выберите встроенную тему".into();
                        } else {
                            compact = enabled;
                            force = true;
                            dirty = true;
                            status = output::Status::default();
                            count = count_models(compact);
                            if !compact {
                                mini = None;
                                small = None;
                                mini_key = None;
                            }
                        }
                    }
                    Cmd::ClipPick if editing && mode == Mode::Idle && job.is_none() => {
                        let pick = || -> Result<_, String> {
                            let Some(path) = settings::choose_file(owner, false, false)? else {
                                return Ok(None);
                            };
                            let info = crate::clip_job::probe(&path)?;
                            Ok(Some((path, info)))
                        };
                        clip_event.0 += 1;
                        clip_event.1 = match pick() {
                            Ok(Some(src)) => {
                                clip_source = Some(src);
                                clip_id += 1;
                                shared.lock().unwrap().clip = None;
                                "Открыт новый ролик".into()
                            }
                            Ok(None) => "Выбор отменён".into(),
                            Err(e) => e,
                        };
                    }
                    Cmd::ClipPreview { edit } if editing && job.is_none() => {
                        shared.lock().unwrap().clip =
                            clip_source.as_ref().and_then(|(path, info)| {
                                edit.filter(|e| e.valid(info.duration)).map(|edit| {
                                    Arc::new(crate::clip::Preview {
                                        source: path.clone(),
                                        edit,
                                    })
                                })
                            });
                        continue;
                    }
                    Cmd::ClipCancel => {
                        job = None;
                        clip_event.0 += 1;
                        clip_event.1 = "Обработка отменена".into();
                    }
                    Cmd::ClipSave {
                        key: target,
                        design,
                        edit,
                        action,
                    } if job.is_none() => {
                        use crate::clip_job::Action;
                        let save = || -> Result<String, String> {
                            if !editing
                                || mode != Mode::Idle
                                || target != key
                                || !design.valid(&engine.theme)
                            {
                                return Err("Проверьте макет и остановите вывод".into());
                            }
                            let mut draft = studio.clone();
                            draft.designs.insert(key.clone(), design);
                            if let Some(edit) = edit {
                                let (src, info) =
                                    clip_source.as_ref().ok_or("Сначала откройте ролик")?;
                                if !edit.valid(info.duration) {
                                    return Err("Проверьте начало, конец и скорость".into());
                                }
                                job = crate::clip_job::Job::start(
                                    action,
                                    owner,
                                    key.clone(),
                                    draft,
                                    src,
                                    edit,
                                    landscape,
                                    video.fps,
                                )?;
                                return Ok(if job.is_some() {
                                    "Обработка видео"
                                } else {
                                    "Сохранение отменено"
                                }
                                .into());
                            }
                            if action != Action::Theme {
                                return Err("Сначала откройте ролик".into());
                            }
                            let Some(path) = settings::choose_file(owner, true, true)? else {
                                return Ok("Сохранение отменено".into());
                            };
                            let dir = settings::directory().ok_or("Нет папки профиля")?;
                            let p = package::active(&dir, slot, current, landscape, black)?;
                            if video.background == Background::Movie {
                                package::video_check(&dir.join("background.mp4"))?
                            }
                            p.export(
                                &path,
                                &dir,
                                slot,
                                current,
                                landscape,
                                &draft,
                                video.background,
                            )?;
                            Ok("Копия темы сохранена".into())
                        };
                        clip_event.0 += 1;
                        clip_event.1 = save().unwrap_or_else(|e| e);
                    }
                    Cmd::ChooseMovie if mode == Mode::Idle && !compact => {
                        match settings::choose_movie(owner) {
                            Ok(true) => {
                                has_movie = true;
                                generation += 1;
                                next = Instant::now();
                                video.background = crate::stream::Background::Movie;
                                if video.mode == OutputMode::Still {
                                    video.mode = OutputMode::Auto;
                                }
                                dirty = true;
                                note = "MP4 выбран. Фон движется при выводе H.264.".into();
                            }
                            Err(e) => note = e,
                            _ => {}
                        }
                    }
                    Cmd::Video { options }
                        if mode == Mode::Idle
                            && !compact
                            && options.valid()
                            && (options.background != Background::Bundle
                                || book.as_ref().is_some_and(Package::has_video)) =>
                    {
                        dirty = video != options;
                        video = options;
                        next = Instant::now();
                        status = output::Status::default();
                    }
                    Cmd::Startup { enabled } => {
                        if !shell::set_startup(enabled) {
                            note = "Не удалось изменить автозапуск".into()
                        }
                        startup = shell::startup();
                    }
                    Cmd::Visible { value } => {
                        visible = value;
                        if !visible {
                            job = None;
                            clip_source = None;
                            shared.lock().unwrap().clip = None;
                            inspect = false;
                            editing = false;
                            confirming = false;
                            shared.lock().unwrap().draft = None;
                            continue;
                        }
                        force = true;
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
                        note = "Раскладка сохранена".into();
                        imported = Some((3, Engine::new(crate::builtin(3, landscape).unwrap())));
                    }
                    Cmd::Reconnect if recovery.can_release(mode) && !resume => {
                        mode = Mode::Releasing;
                        note = "Освобождаю USB".into();
                        pending_frame = false;
                        tune = false;
                    }
                    Cmd::Scan => {
                        vendor = panel::vendor_running();
                        count = count_models(compact);
                    }
                    Cmd::Scene { id } if mode != Mode::Once => {
                        cycle_at = Instant::now() + Duration::from_secs(studio.cycle.seconds);
                        if let Some(b) = crate::builtin(id, landscape) {
                            if id != current {
                                imported = Some((id, Engine::new(b)));
                            }
                        }
                    }
                    Cmd::Orientation { landscape: target }
                        if mode != Mode::Once && target != landscape =>
                    {
                        if let Some(b) = crate::builtin(current, target) {
                            imported = Some((current, Engine::new(b)));
                        } else if let Some(p) = book.as_ref().filter(|p| p.paired()) {
                            imported = Some((current, p.engine(target)));
                        }
                    }
                    Cmd::Import if !compact && !editing && mode == Mode::Idle => {
                        picked.0 += 1;
                        picked.1 = None;
                        picked.2.clear();
                        let result = settings::choose_file(owner, true, false).and_then(|path| {
                            path.map(|p| gallery.lock().unwrap().add(&p)).transpose()
                        });
                        match result {
                            Ok(id) => picked.1 = id,
                            Err(err) => picked.2 = err,
                        }
                    }
                    Cmd::UseTheme {
                        id,
                        landscape: wide,
                    } if !compact && !editing && mode == Mode::Idle => {
                        if let Some(bytes) = crate::builtin(id, wide) {
                            imported = Some((id, Engine::new(bytes)))
                        } else {
                            match gallery.lock().unwrap().path(id, wide) {
                                Ok(path) => requested = Some((path, wide)),
                                Err(e) => note = e,
                            }
                        }
                    }
                    Cmd::Export if !compact && !editing && mode == Mode::Idle => {
                        let export = || -> Result<bool, String> {
                            let Some(path) = settings::choose_file(owner, true, true)? else {
                                return Ok(false);
                            };
                            let dir = settings::directory().ok_or("Нет папки профиля")?;
                            let p = package::active(&dir, slot, current, landscape, black)?;
                            if video.background == Background::Movie {
                                package::video_check(&dir.join("background.mp4"))?;
                            }
                            p.export(
                                &path,
                                &dir,
                                slot,
                                current,
                                landscape,
                                &studio,
                                video.background,
                            )?;
                            Ok(true)
                        };
                        match export() {
                            Ok(true) => note = "Тема .cjtheme v2 сохранена".into(),
                            Ok(false) => {}
                            Err(err) => note = err,
                        }
                    }
                    Cmd::Rate { ms } => {
                        if settings::valid_rate(ms) {
                            dirty = ms != interval;
                            interval = ms;
                            next = Instant::now();
                        }
                    }
                    Cmd::Brightness { value } => {
                        dirty = brightness != value;
                        brightness = value.clamp(1, 100);
                        if mode == Mode::Live {
                            tune = true
                        }
                    }
                    Cmd::Flip => {
                        dirty = true;
                        flip = !flip;
                        force = true
                    }
                    Cmd::Once | Cmd::Start if mode == Mode::Idle && !busy => {
                        vendor = panel::vendor_running();
                        count = count_models(compact);
                        if vendor {
                            note = "Сначала закройте TURZX".into()
                        } else if count != Some(1) {
                            note = "Подключите одну панель TURZX".into()
                        } else {
                            status = output::Status::default();
                            resume = false;
                            recovery = Recovery::default();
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
                    Cmd::Stop if matches!(mode, Mode::Live | Mode::Waiting | Mode::Releasing) => {
                        recovery = Recovery::default();
                        mode = Mode::Stopping;
                    }
                    _ => {}
                }
            }
        }
        let finished = job.as_mut().map(|j| j.ready());
        let mut completed = None;
        if let Some(result) = finished {
            quiet = false;
            if !matches!(result, Ok(false)) {
                let j = job.take().unwrap();
                clip_event.0 += 1;
                clip_event.1 = match result.and_then(|_| {
                    if j.key != key || !editing || mode != Mode::Idle {
                        return Err("Тема изменилась".into());
                    }
                    j.finish(slot, current, landscape, black)
                }) {
                    Ok(Some(path)) => {
                        requested = Some((path, landscape));
                        completed = Some(j);
                        String::new()
                    }
                    Ok(None) => {
                        if j.action == crate::clip_job::Action::Mp4 {
                            "MP4 сохранён".into()
                        } else {
                            "Копия темы сохранена".into()
                        }
                    }
                    Err(e) => e,
                };
            }
        }
        if let Some((path, wide)) = requested {
            let mut open = || -> Result<Option<(usize, Engine)>, String> {
                let dir = settings::directory().ok_or("Нет папки профиля")?;
                let pending = matches!(slot, Some(package::Slot::Import(false)));
                let p = Package::stage(&dir, pending, &path, package::video_check)?;
                if let Some(id) = p.builtin {
                    return Ok(Some((
                        id,
                        Engine::new(crate::builtin(id, p.first()).unwrap())?,
                    )));
                }
                let e = p.engine(wide)?;
                if matches!(slot, Some(package::Slot::Favorite(_)))
                    || !package::same_import(&dir, slot, pending)
                {
                    let mut changed = studio.clone();
                    for wide in [false, true] {
                        changed.designs.remove(&studio::key(SCENES.len(), wide));
                    }
                    changed.save().map_err(|_| "Не удалось сохранить профиль")?;
                    studio = changed;
                }
                slot = Some(pending.into());
                video = p.options(video);
                book = Some(p);
                Ok(Some((SCENES.len(), e)))
            };
            match open() {
                Ok(Some((id, e))) => {
                    if completed.is_some() {
                        revision += 1;
                        clip_source = None;
                        shared.lock().unwrap().clip = None;
                        clip_event.1 = "Видеофон применён к копии темы".into();
                    }
                    imported = Some((id, Ok(e)))
                }
                Ok(None) => {}
                Err(e) => {
                    if completed.is_some() {
                        clip_event.1 = e.clone()
                    }
                    note = e
                }
            }
        }
        let builtin_list = crate::favorites::Favorites::default();
        let rotation = if compact {
            &builtin_list
        } else {
            &studio.favorites
        };
        if rotating
            && studio.cycle.enabled
            && !editing
            && !confirming
            && imported.is_none()
            && favorite_pick.is_none()
            && !quitting
            && !dirty
            && !opening
            && !resume
            && matches!(mode, Mode::Idle | Mode::Live)
            && Instant::now() >= cycle_at
        {
            automatic = true;
            favorite_pick = studio.cycle.following(rotation.position(current, slot));
            cycle_at = Instant::now() + Duration::from_secs(studio.cycle.seconds);
        }
        if let Some(first) = favorite_pick {
            let mut pos = first;
            let attempts = if automatic {
                studio.cycle.scenes.len()
            } else {
                1
            };
            for _ in 0..attempts {
                if rotation.position(current, slot) == Some(pos) {
                    break;
                }
                match rotation.open(profile.as_deref(), pos, landscape, compact) {
                    Ok((id, e, package)) => {
                        if automatic && e.theme.landscape() != landscape {
                            note = format!("Тема {} пропущена: нет нужной ориентации", pos + 1);
                            let Some(next) = studio.cycle.following(Some(pos)) else {
                                break;
                            };
                            pos = next;
                            continue;
                        }
                        if let Some((selected, p)) = package {
                            video = p.options(video);
                            slot = Some(selected);
                            book = Some(p);
                        }
                        imported = Some((id, Ok(e)));
                        break;
                    }
                    Err(err) => {
                        note = format!("Избранное {}: {err}", pos + 1);
                        let Some(next) = studio.cycle.following(Some(pos)) else {
                            break;
                        };
                        pos = next;
                    }
                }
            }
        }
        if let Some((id, result)) = imported {
            cycle_at = Instant::now() + Duration::from_secs(studio.cycle.seconds);
            match result {
                Ok(e) => {
                    dirty = !automatic;
                    landscape = e.theme.landscape();
                    if id < SCENES.len() {
                        book = None;
                        if video.background == Background::Bundle {
                            video.background = Background::Theme;
                        }
                    }
                    current = id;
                    engine = e;
                    if id == SCENES.len() {
                        generation += 1;
                    }
                    key = studio::design_key(id, slot, engine.theme.landscape());
                    base = engine
                        .design
                        .clone()
                        .unwrap_or_else(|| Design::from_theme(&engine.theme));
                    let _ = engine.customize(
                        studio
                            .designs
                            .get(&key)
                            .cloned()
                            .or_else(|| (current == SCENES.len()).then(|| base.clone())),
                    );
                    shared.lock().unwrap().draft = None;
                    prefer_jpeg = false;
                    force = true
                }
                Err(e) => note = e,
            }
        }
        if dirty
            && (Settings {
                scene: current,
                package: slot,
                video,
                landscape,
                slots: slots.clone(),
                flip,
                compact,
                black,
                interval,
                brightness,
            })
            .store()
            .is_err()
        {
            note = "Не удалось сохранить настройки".into();
        }
        // Recreate stale USB and encoder handles only after any pending write.
        if !busy && shell::take_resume() && recovery.wake(mode, Instant::now()) {
            status = output::Status::default();
            mode = Mode::Waiting;
            note = "Возобновление работы панели".into();
        }
        if mode == Mode::Waiting && recovery.deadline.is_some_and(|t| Instant::now() >= t) {
            recovery.deadline = None;
            resume = true;
            opening = true;
            tune = true;
            force = true;
            mode = Mode::Live;
        }
        if force || ((visible || mode == Mode::Live) && Instant::now() >= next) {
            quiet = false;
            let at = Instant::now();

            if let Err(e) = engine.background(current, black) {
                note = e;
            }
            let wants = |prefix: &str| {
                engine
                    .theme
                    .widgets
                    .iter()
                    .any(|w| w.sensor.starts_with(prefix))
            };
            let dashboard = compact || current == 3 || wants("SLOT_") || wants("CAP_");
            let needs = |prefix: &str| {
                wants(prefix) || (dashboard && slots.iter().any(|s| s.starts_with(prefix)))
            };
            let detail = inspect || editing || dashboard || current == 4;
            let network = visible || needs("NET") || needs("DOWN") || needs("UPSPEED");
            let host = visible || network || detail || needs("CPU") || needs("RAM");
            system.extended = inspect
                || (editing
                    && slots.iter().any(|v| {
                        v.starts_with("AMD") || v.starts_with("INTEL") || v.starts_with("HW_")
                    }))
                || needs("AMD")
                || needs("INTEL")
                || needs("HW_");
            latest = system.capture(
                visible || needs("GPU"),
                host,
                network,
                detail,
                inspect || editing || needs("DISK"),
                inspect || needs("GPURX") || needs("GPUTX"),
            );
            data::clock(&mut latest, engine.theme.seconds);
            if detail {
                metrics::attach(&mut latest, &slots)
            }
            if !compact && (visible || (mode == Mode::Live && video.mode != OutputMode::Still)) {
                if let Some(style) = &engine.design {
                    latest["_design"] = json!(style);
                }
                latest["_generation"] = json!(generation);
                if current == SCENES.len() {
                    latest["_package"] = json!(slot);
                }
                source = Arc::new(
                    serde_json::to_vec(&(
                        current,
                        engine.theme.landscape(),
                        flip,
                        interval,
                        &latest,
                        black,
                        video.background,
                    ))
                    .unwrap(),
                );
            }
            if visible {
                shared.lock().unwrap().sample = source.clone();
            }
            if let Some(obj) = latest.as_object_mut() {
                obj.remove("_design");
                obj.remove("_generation");
                obj.remove("_package");
            }
            sample += 1;
            sample_us = at.elapsed().as_micros();
            let start = Instant::now();
            if compact {
                if mini_key != Some((current, landscape, black)) {
                    mini = Some(crate::compact::layout(current, landscape, black));
                    mini_key = Some((current, landscape, black));
                }
                let e = mini.as_mut().unwrap();
                if e.update(&latest) || force {
                    small = Some(Arc::new(crate::compact::Frame::new(
                        landscape,
                        flip,
                        e.screen_rgba(),
                    )));
                    let image = Arc::new(e.png());
                    let mut display = shared.lock().unwrap();
                    display.frame = image.clone();
                    display.thumbnail = image;
                    drop(display);
                    sequence += 1;
                    if mode == Mode::Live || opening {
                        pending_frame = true;
                    }
                }
                encode_us = start.elapsed().as_micros();
            } else if (!inspect || mode != Mode::Idle || force)
                && (force || status.fps == 0 || Instant::now() >= preview_due)
                && (engine.update(&latest) || force)
            {
                engine.prepare(flip);
                match engine.packet(&mut prefer_jpeg) {
                    Ok(frame) => {
                        // Keep full size for USB, fallback and zoom. Limit duplicate
                        // rendering while the encoder is producing its own frames.
                        let thumb = if visible {
                            engine.thumbnail().ok().map(Arc::new)
                        } else {
                            None
                        };
                        let mut display = shared.lock().unwrap();
                        display.frame = Arc::new(frame);
                        display.thumbnail = thumb.unwrap_or_else(|| display.frame.clone());
                        drop(display);
                        preview_due =
                            Instant::now() + Duration::from_millis(if visible { 430 } else { 950 });
                        sequence += 1;
                        if (mode == Mode::Live && status.fps == 0) || opening {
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
        if mode == Mode::Live && !busy && status.fps > 0 && Instant::now() >= beat {
            pending_frame = true;
            let period = Duration::from_secs_f64(1. / status.fps as f64);
            beat += period;
            if beat <= Instant::now() {
                beat = Instant::now() + period;
            }
        }
        if mode == Mode::Idle {
            if quitting {
                break;
            }
            pending_frame = false;
            tune = false;
            opening = false;
        }
        if !busy && (pending_frame || tune || matches!(mode, Mode::Stopping | Mode::Releasing)) {
            let job = output::Transfer {
                compact,
                small: if pending_frame && compact {
                    small.clone()
                } else {
                    None
                },
                open: opening,
                resume,
                once: mode == Mode::Once,
                close: matches!(mode, Mode::Stopping | Mode::Releasing),
                release: mode == Mode::Releasing,
                brightness: tune.then_some(brightness),
                video: if !compact
                    && mode == Mode::Live
                    && (status.fps > 0 || status.fallback.is_empty())
                {
                    video
                } else {
                    Options::default()
                },
                sample: source.clone(),
                frame: (pending_frame || matches!(mode, Mode::Stopping | Mode::Releasing))
                    .then(|| shared.lock().unwrap().frame.clone()),
            };
            if output.send(job).is_err() {
                break;
            }
            busy = true;
            pending_frame = false;
            opening = false;
            tune = false;
        }
        if !visible || quiet || quitting {
            continue;
        }
        let size = shared.lock().unwrap().frame.len();
        let shown = mini.as_ref().unwrap_or(&engine);
        let clip=clip_source.as_ref().map(|(path,info)|json!({"id":clip_id,"name":path.file_name().unwrap_or_default().to_string_lossy(),"info":info}));
        let editor = editing
            .then(|| json!({"key":key,"clip":clip,"event":clip_event,"progress":job.as_ref().map(|j|j.percent()),"base":base,"design":engine.design,"revision":revision}));
        let state = json!({"favorites":favorites,"activeFavorite":studio.favorites.position(current,slot),"pinEvent":pin_event,"picked":picked,"paired":book.as_ref().is_some_and(Package::paired),"bundled":book.as_ref().is_some_and(Package::has_video),"generation":generation,"editor":editor,"cycle":studio.cycle,"compact":compact,"hasMovie":has_movie,"black":black,"video":if compact{Options::default()}else{video},"stream":status,"actual":rate,"name":engine.theme.name,"w":shown.theme.width,"h":shown.theme.height,
            "seq":sequence,"scene":current,"ms":interval,"brightness":brightness,"flip":flip,
            "count":count,"vendor":vendor,"canReconnect":recovery.can_release(mode)&&!resume,"live":matches!(mode,Mode::Live|Mode::Waiting|Mode::Releasing),"waiting":matches!(mode,Mode::Waiting|Mode::Releasing) || (mode==Mode::Live && resume),"startup":startup,"sent":sent,"note":note,
            "pending":mode==Mode::Once||mode==Mode::Stopping,"busy":busy,"sample":sample,"sampleUs":sample_us,
            "slots":slots,"bytes":if status.fps>0||compact{status.bytes}else{size},"format":if compact{"RGB565"}else if status.fps>0{"H.264"}else if prefer_jpeg{"JPEG"}else{"PNG"},"us":encode_us,
            "transfer":transfer_ms,"data":latest});
        let bytes = serde_json::to_vec(&state).unwrap();
        shared.lock().unwrap().state = bytes;
        if !notify() {
            break;
        }
    }
}
fn count_models(compact: bool) -> Option<usize> {
    if compact {
        crate::sensors::ports().ok().map(|p| p.len())
    } else {
        panel::count().ok()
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
    let motion = crate::motion::spawn();
    let web=WebViewBuilder::with_web_context(&mut ctx)
        .with_additional_browser_args("--disable-gpu --disable-software-rasterizer --disable-background-networking --disable-extensions")
        .with_asynchronous_custom_protocol("display".into(),move |_,req,responder|{
            if req.uri().path()=="/gallery" || req.uri().path().starts_with("/cover/") {
                let gallery=shared.lock().unwrap().gallery.clone();
                let full=req.uri().query()==Some("full");
                let path=req.uri().path().to_owned();
                std::thread::spawn(move||{
                    let mut gallery=gallery.lock().unwrap();
                    let (status,mime,bytes)=if let Some(key)=path.strip_prefix("/cover/"){
                        match gallery.image(key) {
                            Some(data)=>(200,"image/jpeg",data),
                            None=>(404,"text/plain",vec![])
                        }
                    }else{
                        let dir=if full {std::env::current_exe().ok().and_then(|p|p.parent().map(|d|d.join("themes")))}else{None};
                        let list=gallery.list(dir.as_deref()).unwrap_or_else(|e|json!({"error":e}));
                        (200,"application/json",serde_json::to_vec(&list).unwrap())
                    };
                    drop(gallery);
                    responder.respond(wry::http::Response::builder().status(status).header("Content-Type",mime).header("Cache-Control","no-store").header("X-Content-Type-Options","nosniff").body(bytes).unwrap())
                });
                return;
            }
            if req.uri().path()=="/motion" {
                let v=shared.lock().unwrap();
                let r=crate::motion::Request{sample:v.sample.clone(),draft:v.draft.clone(),clip:v.clip.clone(),full:req.uri().query().is_some_and(|s|s.starts_with("full=1")),reply:responder};
                drop(v);
                if let Err(e)=motion.try_send(r){match e{mpsc::TrySendError::Full(r)|mpsc::TrySendError::Disconnected(r)=>r.finish(None)}}
                return;
            }
            let (mut status,mut mime,mut body)=(200,"text/html; charset=utf-8",Cow::<[u8]>::Borrowed(include_bytes!("../ui/index.html")));
            match req.uri().path(){
                "/"=>{}
                "/gallery.css"=>{mime="text/css";body=Cow::Borrowed(include_bytes!("../ui/gallery.css"));}
                "/gallery.js"=>{mime="text/javascript; charset=utf-8";body=Cow::Borrowed(include_bytes!("../ui/gallery.js"));}
                "/ui.css"=>{mime="text/css";body=Cow::Borrowed(include_bytes!("../ui/ui.css"));}
                "/app.js"=>{mime="text/javascript; charset=utf-8";body=Cow::Borrowed(include_bytes!("../ui/app.js"));}
                "/RussoOne.ttf"=>{mime="font/ttf";body=Cow::Borrowed(include_bytes!("../ui/RussoOne.ttf"));}
                "/state"=>{mime="application/json";let data=shared.lock().unwrap().state.clone();body=Cow::Owned(if data.is_empty(){b"{}".to_vec()}else{data})}
                "/frame"|"/preview"=>{let v=shared.lock().unwrap();let f=if req.uri().path()=="/preview"{v.thumbnail.clone()}else{v.frame.clone()};drop(v);mime=if f.first()==Some(&255){"image/jpeg"}else{"image/png"};body=Cow::Owned(f.as_ref().clone());}
                _=>{status=404;body=Cow::Borrowed(b"");}
            }
            responder.respond(wry::http::Response::builder().status(status)
                .header("Content-Type",mime).header("Cache-Control","no-store")
                .header("X-Content-Type-Options","nosniff")
                .header("Content-Security-Policy","default-src 'self'; style-src 'self' 'unsafe-inline'; object-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'")
                .body(body).unwrap())
        })
        .with_url("display://localhost/").with_background_color((12,15,20,255))
        .with_new_window_req_handler(|_|false)
        .with_navigation_handler(|s|matches!(s.as_str(),"http://display.localhost/"|"display://localhost/"|"about:blank"))
        .with_ipc_handler(move|req|{
            if !matches!(req.uri().host(),Some("display.localhost")|Some("localhost")) || req.body().len()>262144{return}
            if let Ok(cmd)=serde_json::from_str::<Cmd>(req.body()){
                match cmd {
                    Cmd::Minimize=>{let _=proxy.send_event(Notify::Minimize);}
                    Cmd::Visible{..}|Cmd::Quit|Cmd::Complete(_)=>{}
                    _=>{let _=tx.try_send(cmd);}
                }
            }
        }).build(window).expect("WebView2");
    // Older runtimes can lack ICoreWebView2_19.
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    };
    use windows::core::Interface;
    use wry::WebViewExtWindows;
    unsafe {
        if let Ok(core) = web
            .controller()
            .CoreWebView2()
            .and_then(|v| v.cast::<ICoreWebView2_19>())
        {
            let _ = core.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
        }
    }
    (web, ctx)
}
pub fn run() {
    if !shell::first_instance() {
        return;
    }
    let hidden = std::env::args_os().nth(1).is_some_and(|v| v == "--tray");
    let events = EventLoopBuilder::<Notify>::with_user_event().build();
    let area = events
        .primary_monitor()
        .map(|m| m.size().to_logical::<f64>(m.scale_factor()))
        .unwrap_or(tao::dpi::LogicalSize::new(1360., 800.));
    let window = WindowBuilder::new()
        .with_title(shell::title())
        .with_visible(!hidden)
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
    let tray = shell::attach(window.hwnd() as _);
    if hidden && !tray {
        window.set_visible(true)
    }
    let visible = !hidden || !tray;
    let mut browser = visible.then(|| make(&window));
    let feedback = tx.clone();
    let done = proxy.clone();
    let owner = window.hwnd() as isize;
    std::thread::spawn(move || {
        worker(
            rx,
            || proxy.send_event(Notify::Update).is_ok(),
            state,
            feedback,
            visible,
            owner,
        );
        let _ = done.send_event(Notify::Done);
    });
    let mut closing = false;
    events.run(move |e, _, flow| {
        *flow = ControlFlow::Wait;
        match e {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if !closing {
                    closing = true;
                    window.set_visible(false);
                    browser.take();
                    let handle = tx.clone();
                    std::thread::spawn(move || {
                        let _ = handle.send(Cmd::Quit);
                    });
                }
            }
            Event::UserEvent(Notify::Done) => {
                if tray {
                    shell::detach(window.hwnd() as _)
                }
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
                        if tray {
                            window.set_visible(false)
                        }
                        let _ = tx.try_send(Cmd::Visible { value: false });
                    }
                } else if browser.is_none() && window.is_visible() {
                    browser = Some(make(&window));
                    let _ = tx.try_send(Cmd::Visible { value: true });
                }
            }
            _ => {}
        }
    })
}

#[cfg(test)]
#[test]
#[ignore = "uses a disposable profile with four paired video themes and a two minute wall clock test"]
fn windows_favorite_timer() {
    let root = settings::directory().unwrap();
    assert!(root.join("timer-test-only").is_file());
    let shared = Shared::default();
    let gallery = shared.lock().unwrap().gallery.clone();
    let (tx, rx) = std::sync::mpsc::sync_channel(12);
    let feedback = tx.clone();
    let state = shared.clone();
    let (signal, updates) = std::sync::mpsc::channel();
    let join = std::thread::spawn(move || {
        worker(rx, || signal.send(()).is_ok(), state, feedback, true, 0)
    });
    let wait = |predicate: &dyn Fn(&serde_json::Value) -> bool, secs: u64| {
        let end = Instant::now() + Duration::from_secs(secs);
        loop {
            let time = end.saturating_duration_since(Instant::now());
            assert!(!time.is_zero(), "timer stalled");
            updates.recv_timeout(time).unwrap();
            let state: serde_json::Value =
                serde_json::from_slice(&shared.lock().unwrap().state).unwrap();
            assert_eq!(state["live"], false);
            if predicate(&state) {
                return state;
            }
        }
    };
    wait(&|_| true, 15);
    tx.send(Cmd::Confirming { enabled: true }).unwrap();
    for (position, file) in ["Arena", "Orbit", "Prism", "City"].iter().enumerate() {
        let id = gallery
            .lock()
            .unwrap()
            .add(&root.join(format!("{file}-Live.cjtheme")))
            .unwrap();
        tx.send(Cmd::Pin { position, id }).unwrap();
        let reply = wait(&|s| s["pinEvent"][0] == position + 1, 20);
        assert_eq!(reply["pinEvent"][1], "");
    }
    tx.send(Cmd::Favorite { position: 0 }).unwrap();
    wait(&|s| s["activeFavorite"] == 0, 10);
    tx.send(Cmd::Cycle {
        cycle: Cycle {
            enabled: true,
            seconds: 30,
            scenes: vec![0, 1, 2, 3],
        },
    })
    .unwrap();
    wait(&|s| s["cycle"]["enabled"] == true, 10);
    tx.send(Cmd::Confirming { enabled: false }).unwrap();
    let start = Instant::now();
    for (i, pos) in [0, 1, 2, 3, 0].into_iter().enumerate() {
        let s = wait(&|s| s["activeFavorite"] == pos, 38);
        assert_eq!(s["name"], s["favorites"][pos]["name"]);
        assert_eq!(s["bundled"], true);
        assert_eq!(s["video"]["background"], "bundle");
        let elapsed = start.elapsed().as_secs_f64();
        println!("slot {} at {:.2}s", pos + 1, elapsed);
        assert!((elapsed - i as f64 * 30.).abs() < 4.);
    }
    tx.send(Cmd::Quit).unwrap();
    join.join().unwrap();
    let saved = Studio::load();
    let settings = Settings::load(&root);
    assert_eq!(
        saved.favorites.position(settings.scene, settings.package),
        Some(0)
    );
    assert_eq!(saved.cycle.seconds, 30);
    assert!(saved.cycle.enabled);
}
