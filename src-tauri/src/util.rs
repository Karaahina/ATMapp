// Outils communs : dossier de donnees, journal, lecture JSON, acces simples aux valeurs JSON.
use serde_json::{Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static DIR: OnceLock<PathBuf> = OnceLock::new();
/// Nom du journal : atmapp.log (ATMapp) ou collector.log (Collector)
pub static LOG_NAME: OnceLock<&'static str> = OnceLock::new();

/// Dossier des donnees (cle Riot, stats, cache, config, historique).
/// 1) "donnees" a cote de l'exe  2) "donnees" a la racine du projet (compilation sur ce PC)  3) cree a cote de l'exe
pub fn init_dir() -> PathBuf {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|x| x.to_path_buf()));
    if let Some(d) = &exe_dir {
        let c = d.join("donnees");
        if c.is_dir() {
            return c;
        }
    }
    let proj = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("donnees");
    if proj.is_dir() {
        return proj;
    }
    let d = exe_dir.unwrap_or_else(|| PathBuf::from(".")).join("donnees");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn dir() -> &'static PathBuf {
    DIR.get_or_init(init_dir)
}
pub fn path(name: &str) -> PathBuf {
    dir().join(name)
}

pub fn log(m: &str) {
    let line = format!("{} {}\n", chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ"), m);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path(LOG_NAME.get().copied().unwrap_or("atmapp.log"))) {
        let _ = f.write_all(line.as_bytes());
    }
}

pub fn read_json(p: &Path) -> Value {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Object(Map::new()))
}

pub fn load_config() -> Map<String, Value> {
    match read_json(&path("config.json")) {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}
pub fn merge_config(add: Map<String, Value>) {
    let mut c = load_config();
    for (k, v) in add {
        c.insert(k, v);
    }
    let _ = std::fs::write(path("config.json"), Value::Object(c).to_string());
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

// ---- acces "facon JavaScript" aux valeurs JSON (jamais de panique) ----
pub fn vs<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("")
}
pub fn vi(v: &Value, k: &str) -> i64 {
    num(v.get(k).unwrap_or(&Value::Null)) as i64
}
pub fn vf(v: &Value, k: &str) -> f64 {
    num(v.get(k).unwrap_or(&Value::Null))
}
pub fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::String(s) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}
pub fn vb(v: &Value, k: &str) -> bool {
    match v.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Null) | None => false,
        Some(_) => true,
    }
}
pub fn arr(v: &Value) -> &[Value] {
    v.as_array().map(|a| a.as_slice()).unwrap_or(&[])
}
/// a || b (premiere chaine non vide)
pub fn or<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.is_empty() {
        b
    } else {
        a
    }
}
/// Arrondi a 1 decimale exactement comme +(x).toFixed(1) en JavaScript :
/// on regarde la vraie valeur stockee (3.65 vaut 3.6499... -> 3.6) et une egalite parfaite arrondit vers le haut (4.25 -> 4.3).
pub fn r1(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let s = format!("{:.40}", x.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, "0"));
    let d1 = frac.as_bytes()[0] - b'0';
    let rest = &frac[1..];
    let up = rest.as_bytes()[0] >= b'5'; // reste >= 0.05 : on prend le dixieme superieur
    let mut tenths: i64 = int.parse::<i64>().unwrap_or(0) * 10 + d1 as i64;
    if up {
        tenths += 1;
    }
    let v = tenths as f64 / 10.0;
    if x < 0.0 {
        -v
    } else {
        v
    }
}
pub fn letters(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphabetic()).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn arrondi_comme_js() {
        for (x, want) in [
            (3.65, 3.6),
            (4.25, 4.3),
            (4.95, 5.0),
            (3.7111, 3.7),
            (0.05, 0.1),
            (2.0, 2.0),
            (-3.65, -3.6),
            (1.45, 1.4),
            (1.55, 1.6),
        ] {
            assert_eq!(super::r1(x), want, "{x}");
        }
    }
}
