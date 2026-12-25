use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
use clock::{
    Clock, MAX_ALARMS,
    home_assistant::{GAME_NAMES, PAGE_SWITCHES, PAGES, SETTINGS_PAGES, State, WEATHER},
};
use serde_json::{Value, json};

fn on(b: bool) -> &'static str {
    if b { "ON" } else { "OFF" }
}

pub fn state(clock: &Clock, pending: &str) -> String {
    let s = State::from(clock);
    let at = clock.destination();
    let mut result = json!({
        "page":clock.page(),"destination":at,
        "weather":(clock.page()=="Weather").then_some(at),
        "animation":(clock.page()=="Animations").then_some(at),
        "game":(clock.page()=="Games").then_some(at),
        "settings":(clock.page()=="Settings" && SETTINGS_PAGES.contains(&at)).then_some(at),
        "face":clock.face_name(s.face),"brightness":s.brightness,"volume":s.volume,
        "alarm_volume":s.alarm_volume,
        "contrast":s.contrast,"snooze":s.snooze_minutes,"mute":on(s.animations_muted),
        "ringing":on(s.ringing),"snoozing":on(clock.snoozing()),
        "next":clock.next_alarm().map(|(h,m)|format!("{h:02}:{m:02}")).unwrap_or_else(||"None".into()),
        "pending":if pending.is_empty(){"None"}else{pending},
    });
    for (i, key) in PAGE_SWITCHES.iter().enumerate() {
        result[*key] = json!(on(clock.settings().page_visible(i)));
    }
    for i in 0..MAX_ALARMS {
        let prefix = format!("alarm{}", i + 1);
        let a = clock.slot(i);
        result[format!("{prefix}_present")] = json!(a.is_some());
        if let Some(a) = a {
            result[format!("{prefix}_time")] = json!(format!("{:02}:{:02}:00", a.hour, a.minute));
            result[format!("{prefix}_tone")] = json!(a.sound.name());
            result[format!("{prefix}_enabled")] = json!(on(a.enabled));
            result[format!("{prefix}_puzzle")] = json!(on(a.puzzle));
        }
    }
    result.to_string()
}

type Item = (&'static str, &'static str, &'static str);
const MAIN: &[Item] = &[
    ("select", "page", "Page"),
    ("sensor", "destination", "Current view"),
    ("select", "weather", "Weather view"),
    ("select", "animation", "Animation"),
    ("select", "game", "Game"),
    ("select", "settings", "Settings view"),
    ("select", "face", "Clock face"),
    ("number", "brightness", "Brightness"),
    ("number", "volume", "Volume"),
    ("number", "alarm_volume", "Alarm volume"),
    ("number", "contrast", "Contrast"),
    ("number", "snooze", "Snooze minutes"),
    ("switch", "mute", "Mute artwork"),
    ("switch", PAGE_SWITCHES[0], "Show time"),
    ("switch", PAGE_SWITCHES[1], "Show alarms"),
    ("switch", PAGE_SWITCHES[2], "Show weather"),
    ("switch", PAGE_SWITCHES[3], "Show animations"),
    ("switch", PAGE_SWITCHES[4], "Show music"),
    ("switch", PAGE_SWITCHES[5], "Show games"),
    ("switch", PAGE_SWITCHES[6], "Show live"),
    ("switch", PAGE_SWITCHES[7], "Show settings"),
    ("binary_sensor", "ringing", "Ringing"),
    ("binary_sensor", "snoozing", "Snoozing"),
    ("sensor", "next", "Next alarm"),
    ("button", "snooze_now", "Snooze"),
    ("button", "dismiss", "Dismiss"),
    ("button", "add", "Add disabled alarm"),
    ("time", "manual_time", "Set local time"),
    ("button", "reset", "Request factory reset"),
    ("sensor", "pending", "Pending confirmation"),
    ("button", "confirm", "Confirm within 15 seconds"),
    // Empty retained discovery removes the old wireless update control.
    ("update", "install", ""),
];
const ALARM: &[Item] = &[
    ("time", "time", "time"),
    ("switch", "enabled", "enabled"),
    ("select", "tone", "tone"),
    ("switch", "puzzle", "puzzle"),
    ("button", "open", "edit on clock"),
    ("button", "delete", "request deletion"),
];

/// Build one entity at a time. Even at eight alarms the device never queues an entire HA catalog.
pub fn entity(index: usize, id: &str, url: &str, clock: &Clock) -> Option<(String, String)> {
    let alarm = index.checked_sub(MAIN.len()).map(|i| i / ALARM.len() + 1);
    let (kind, key, label) = if let Some(n) = alarm {
        if n > MAX_ALARMS {
            return None;
        }
        ALARM[(index - MAIN.len()) % ALARM.len()]
    } else {
        MAIN[index]
    };
    let name = alarm.map_or_else(|| label.to_string(), |i| format!("Alarm {i} {label}"));
    let field = alarm.map_or_else(|| key.to_string(), |i| format!("alarm{i}_{key}"));
    let base = format!("matrix_clock/{id}");
    let uid = format!("matrix_clock_{id}");
    let topic = format!("homeassistant/{kind}/{uid}/{field}/config");
    if kind == "update" || alarm.is_some_and(|i| clock.slot(i - 1).is_none()) {
        return Some((topic, String::new()));
    }
    let mut msg = json!({
        "name":name,"unique_id":format!("{uid}_{field}"),
        "availability_topic":format!("{base}/availability"),
        "device":{"identifiers":[uid],"name":format!("Matrix clock {id}"),"model":"64 x 32","manufacturer":"Matrix clock"}
    });
    if !url.is_empty() {
        msg["device"]["configuration_url"] = json!(url);
    }
    if kind != "button" && key != "manual_time" {
        msg["state_topic"] = json!(format!("{base}/state"));
        msg["value_template"] = json!(format!("{{{{ value_json.{field} | default(none) }}}}"));
    }
    if !matches!(kind, "sensor" | "binary_sensor") {
        msg["command_topic"] = json!(format!("{base}/set/{field}"));
    }
    match kind {
        "number" => {
            msg["min"] = json!(1);
            msg["max"] = json!(if key == "snooze" { 30 } else { 10 });
            msg["step"] = json!(1);
        }
        "select" => {
            msg["options"] = match key {
                "page" => json!(PAGES),
                "weather" => json!(WEATHER),
                "settings" => json!(SETTINGS_PAGES),
                "game" => json!(GAME_NAMES),
                "face" => json!(clock.face_options().map(|(_, n)| n).collect::<Vec<_>>()),
                "animation" => json!(clock.scene_options().map(|(_, n)| n).collect::<Vec<_>>()),
                _ => json!(["Classic", "Birds", "Sunrise", "Chimes"]),
            }
        }
        "time" => {
            msg["command_template"] = json!("{{ value.strftime('%H:%M:00') }}");
            if key == "manual_time" {
                msg["optimistic"] = Value::Bool(true);
            }
        }
        _ => {}
    }
    Some((topic, msg.to_string()))
}
