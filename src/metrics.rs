use serde_json::{json, Value};
pub type Slots = [String; 8];
pub fn defaults() -> Slots {
    [
        "CPULOAD",
        "GPULOAD",
        "GPUTEMP",
        "GPUPWR",
        "RAM_GB",
        "GPURAM",
        "DOWNDSPEED",
        "UPSPEED",
    ]
    .map(str::to_owned)
}
pub fn valid(slots: &Slots) -> bool {
    slots.iter().all(|s| {
        !s.is_empty()
            && s.len() <= 32
            && s.bytes()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_')
            && !s.starts_with("SLOT")
    })
}
pub fn attach(d: &mut Value, slots: &Slots) {
    let mut items = json!({});
    let mut add = |id: &str, group: &str, name: &str, unit: &str, digits: usize, n: Option<f64>| {
        let n = n.filter(|x| x.is_finite());
        let plain = n
            .map(|x| format!("{x:.digits$}"))
            .unwrap_or_else(|| "-".into());
        let sep = if unit == "%" || unit == "°C" || unit.is_empty() {
            ""
        } else {
            " "
        };
        let formatted = if n.is_some() {
            format!("{plain}{sep}{unit}")
        } else {
            plain.clone()
        };
        items[id] = json!({"group":group,"name":name,"value":n,"plain":plain,"unit":unit,"formatted":formatted});
    };
    let m = &d["memory"];
    let g = &d["gpu"];
    let v = &g["memory"];
    for (id, group, name, unit, digits) in [
        ("CPULOAD", "CPU", "Загрузка CPU", "%", 0),
        ("GPULOAD", "GPU", "Загрузка GPU", "%", 0),
        ("GPUTEMP", "GPU", "Температура GPU", "°C", 0),
        ("GPUPWR", "GPU", "Мощность GPU", "Вт", 0),
        ("GPUCLOCK", "GPU", "Частота GPU", "МГц", 0),
        ("GPUFAN", "GPU", "Вентилятор GPU", "%", 0),
        ("RAMLOAD", "Память", "Загрузка ОЗУ", "%", 0),
        ("RAM_GB", "Память", "Занято ОЗУ", "ГБ", 1),
        ("GPURAMLOAD", "Память", "Загрузка VRAM", "%", 0),
        ("GPURAM", "Память", "Занято VRAM", "ГБ", 1),
        ("DOWNDSPEED", "Сеть", "Приём", "Мбит/с", 1),
        ("UPSPEED", "Сеть", "Передача", "Мбит/с", 1),
    ] {
        add(id, group, name, unit, digits, crate::data::value(d, id))
    }
    let sub = |m: &Value| m[1].as_f64().zip(m[0].as_f64()).map(|(a, b)| a - b);
    for (id, name, n) in [
        ("RAMTOTAL", "Объём ОЗУ", m[1].as_f64()),
        ("RAMFREE", "Доступно ОЗУ", sub(m)),
        ("GPUFREE", "Свободно VRAM", sub(v)),
        ("GPUTOTAL", "Объём VRAM", v[1].as_f64()),
        ("COMMIT", "Выделено", m[2].as_f64()),
        ("COMMITLIMIT", "Лимит выделения", m[3].as_f64()),
        ("CACHE", "Кэш Windows", d["perf"]["cache"].as_f64()),
        ("KERNEL", "Память ядра", d["perf"]["kernel"].as_f64()),
        ("COMMITPEAK", "Пик выделения", d["perf"]["peak"].as_f64()),
    ] {
        add(id, "Память", name, "ГБ", 1, n)
    }
    for (id, name, unit, n) in [
        ("GPUMEMCLOCK", "Частота VRAM", "МГц", &g["vram"]["mhz"]),
        ("GPUMEMMAX", "Макс. частота VRAM", "МГц", &g["vram"]["max"]),
        ("GPUMAX", "Макс. частота GPU", "МГц", &g["graphics"]["max"]),
        ("GPUBUS", "Активность памяти", "%", &g["bus"]),
        ("GPUSM", "Частота SM", "МГц", &g["more"]["sm"]),
        ("GPULIMIT", "Лимит мощности", "Вт", &g["more"]["limit"]),
        ("GPUENC", "Кодировщик", "%", &g["more"]["enc"]),
        ("GPUDEC", "Декодировщик", "%", &g["more"]["dec"]),
        ("GPUSTATE", "P-State GPU", "", &g["more"]["state"]),
        ("GPUPCIE", "Поколение PCIe", "", &g["more"]["pcie"]),
        ("GPULANES", "Линии PCIe", "", &g["more"]["lanes"]),
        ("GPURX", "PCIe приём", "МиБ/с", &g["more"]["pcierx"]),
        ("GPUTX", "PCIe передача", "МиБ/с", &g["more"]["pcietx"]),
    ] {
        add(
            id,
            "GPU",
            name,
            unit,
            usize::from(unit == "МиБ/с"),
            n.as_f64(),
        )
    }
    for (id, name, unit, n) in [
        ("NETPPS", "Пакеты", "пак/с", &d["pps"]),
        ("NETRX", "Получено", "ГиБ", &d["net"]["rx"]),
        ("NETTX", "Отправлено", "ГиБ", &d["net"]["tx"]),
        ("NETLINK", "Скорость линии", "Мбит/с", &d["net"]["speed"]),
        ("NETCOUNT", "Адаптеры", "", &d["net"]["count"]),
        ("NETERRORS", "Ошибки сети", "", &d["net"]["errors"]),
        ("NETDROPS", "Потери пакетов", "", &d["net"]["drops"]),
    ] {
        add(
            id,
            "Сеть",
            name,
            unit,
            usize::from(unit == "ГиБ"),
            n.as_f64(),
        )
    }
    for (id, name, field) in [
        ("PROCESSES", "Процессы", "processes"),
        ("THREADS", "Потоки", "threads"),
        ("HANDLES", "Дескрипторы", "handles"),
    ] {
        add(id, "Система", name, "", 0, d["perf"][field].as_f64())
    }
    add(
        "UPTIME",
        "Система",
        "Время работы",
        "ч",
        1,
        d["uptime"].as_f64().map(|x| x / 3600.),
    );
    if let Some(cores) = d["cores"].as_array() {
        add(
            "CPUMAX",
            "CPU",
            "Пик по потокам",
            "%",
            0,
            cores.iter().filter_map(Value::as_f64).reduce(f64::max),
        );
        for (i, c) in cores.iter().enumerate() {
            add(
                &format!("CPU{}", i + 1),
                "CPU",
                &format!("Поток CPU {:02}", i + 1),
                "%",
                0,
                c.as_f64(),
            )
        }
    }
    if let Some(vols) = d["volumes"].as_array() {
        for disk in vols {
            let Some(letter) = disk["drive"].as_str().and_then(|s| s.chars().next()) else {
                continue;
            };
            let Some((total, free)) = disk["total"].as_f64().zip(disk["free"].as_f64()) else {
                continue;
            };
            if total <= 0. {
                continue;
            }
            for (suffix, label, unit, n) in [
                ("LOAD", "Загрузка", "%", 100. * (1. - free / total)),
                ("FREE", "Свободно", "ГиБ", free / 1073741824.),
                ("USED", "Занято", "ГиБ", (total - free) / 1073741824.),
                ("TOTAL", "Объём", "ГиБ", total / 1073741824.),
            ] {
                add(
                    &format!("DISK{letter}_{suffix}"),
                    "Диски",
                    &format!("{label} {letter}:"),
                    unit,
                    1,
                    Some(n),
                )
            }
        }
    }
    if let Some(rows) = d["extra"].as_array() {
        for row in rows {
            if let (Some(id), Some(label), Some(unit), Some(n), Some(group)) = (
                row[0].as_str(),
                row[1].as_str(),
                row[2].as_str(),
                row[3].as_f64(),
                row[4].as_str(),
            ) {
                add(
                    id,
                    group,
                    label,
                    unit,
                    match unit {
                        "В" => 3,
                        "ГиБ" => 2,
                        "°C" | "Вт" => 1,
                        _ => 0,
                    },
                    Some(n),
                )
            }
        }
    }
    let mut captions = json!({});
    for (i, id) in slots.iter().enumerate() {
        captions[format!("CAP_{i}")] = json!(items[id]["name"].as_str().unwrap_or(id));
        items[format!("SLOT_{i}")] = items[id].clone();
    }
    d["metrics"] = items;
    d["captions"] = captions;
}
#[test]
fn remap_and_missing_values() {
    let mut d =
        json!({"memory":[20,80],"cores":[5,45],"volumes":[{"drive":"C:","total":100,"free":40}]});
    let mut ids = defaults();
    ids[0] = "DISKC_LOAD".into();
    attach(&mut d, &ids);
    assert_eq!(crate::data::value(&d, "SLOT_0"), Some(60.));
    assert_eq!(crate::data::value(&d, "CPUMAX"), Some(45.));
    assert_eq!(crate::data::label(&d, "SLOT_1", true), "-");
    assert_eq!(crate::data::label(&d, "CAP_0", true), "Загрузка C:");
    assert!(valid(&ids));
    ids[0] = "../A".into();
    assert!(!valid(&ids));
}
