use chrono::{Datelike, Local};
use serde_json::{json, Value};

pub fn sample(i: usize) -> Value {
    let t = i as f64;
    json!({"cpu":(43.+18.*(t*0.24).sin()).round(),"memory":[37.5,96.0],"processor":"Ryzen 9 9950X",
      "down":(128.+88.*(t*0.32).sin()+38.*(t*1.41).cos()).max(0.),"up":34.,
      "gpu":{"name":"RTX 5090","temp":61,"load":(71.+14.*(t*0.44).cos()).round(),"watts":376,"fan":47,"graphics":{"mhz":2685},"memory":[20.,32.]}})
}
#[cfg(windows)]
#[derive(Default)]
pub struct System {
    host: crate::host::Host,
    gpu: Option<crate::nvml::Gpu>,
    tried: bool,
}
#[cfg(windows)]
impl System {
    pub fn read(&mut self, need_gpu: bool, need_host: bool) -> Value {
        let mut d = if need_host {
            self.host.read()
        } else {
            json!({})
        };
        if let Some(rows) = d["links"].as_array() {
            let (mut down, mut up) = (0., 0.);
            let mut ok = false;
            for l in rows.iter().filter(|l| l[3] == true) {
                down += l[1].as_f64().unwrap_or_default();
                up += l[2].as_f64().unwrap_or_default();
                ok = true;
            }
            if ok {
                d["down"] = json!(down);
                d["up"] = json!(up);
            }
        }
        d.as_object_mut().unwrap().remove("links");
        if need_gpu {
            if !self.tried {
                self.gpu = crate::nvml::Gpu::open();
                self.tried = true;
            }
            if let Some(g) = self.gpu.as_ref() {
                d["gpu"] = g.read();
            }
        }
        d
    }
}
pub fn clock(d: &mut Value, seconds: bool) {
    let t = Local::now();
    d["time"] = json!(t
        .format(if seconds { "%H:%M:%S" } else { "%H:%M" })
        .to_string());
    d["date"] = json!(t.format("%d.%m.%Y").to_string());
    d["day"] = json!(
        [
            "ПОНЕДЕЛЬНИК",
            "ВТОРНИК",
            "СРЕДА",
            "ЧЕТВЕРГ",
            "ПЯТНИЦА",
            "СУББОТА",
            "ВОСКРЕСЕНЬЕ"
        ][t.weekday().num_days_from_monday() as usize]
    );
}
fn pct(mem: &Value) -> Option<f64> {
    let t = mem[1].as_f64()?;
    if t <= 0. {
        None
    } else {
        Some(100. * mem[0].as_f64()? / t)
    }
}
pub fn value(d: &Value, key: &str) -> Option<f64> {
    let gpu = &d["gpu"];
    match key {
        "CPULOAD" => &d["cpu"],
        "GPULOAD" => &gpu["load"],
        "GPUTEMP" => &gpu["temp"],
        "GPUPWR" => &gpu["watts"],
        "GPUCLOCK" => &gpu["graphics"]["mhz"],
        "GPUFAN" => &gpu["fan"],
        "RAMLOAD" => return pct(&d["memory"]),
        "GPURAMLOAD" => return pct(&gpu["memory"]),
        "RAM_GB" => &d["memory"][0],
        "GPURAM" => &gpu["memory"][0],
        "DOWNDSPEED" => &d["down"],
        "UPSPEED" => &d["up"],
        _ => return None,
    }
    .as_f64()
}
pub fn label(d: &Value, key: &str, unit: bool) -> String {
    let s = match key {
        "TIME" => &d["time"],
        "DAY" => &d["day"],
        "DATE" => &d["date"],
        "CPUMODEL" => &d["processor"],
        "GPUMODEL" => &d["gpu"]["name"],
        _ => &Value::Null,
    };
    if let Some(l) = s.as_str() {
        return l.to_owned();
    }
    let Some(n) = value(d, key) else {
        return "-".into();
    };
    let (u, places) = match key {
        "GPUPWR" => (" Вт", 0),
        "GPUTEMP" => ("°C", 0),
        "GPUCLOCK" => (" МГц", 0),
        "RAM_GB" | "GPURAM" => (" ГБ", 1),
        "DOWNDSPEED" | "UPSPEED" => (" Мбит/с", usize::from(n < 100.)),
        _ => ("%", 0),
    };
    format!("{n:.places$}{}", if unit { u } else { "" })
}

#[test]
fn missing_sensor_and_zero() {
    let empty = json!({});
    assert_eq!(label(&empty, "GPUTEMP", true), "-");
    assert_eq!(label(&json!({"cpu":0.0}), "CPULOAD", true), "0%");
    assert_eq!(value(&json!({"memory":[5.,0.]}), "RAMLOAD"), None);
    assert_eq!(
        value(&json!({"gpu":{"memory":[8.,32.]}}), "GPURAMLOAD"),
        Some(25.)
    );
}
