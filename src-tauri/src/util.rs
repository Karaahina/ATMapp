// Outils communs : dossier de donnees, journal, lecture JSON, acces simples aux valeurs JSON.
use serde_json::{Map, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static DIR: OnceLock<PathBuf> = OnceLock::new();
/// Nom du journal : atmapp.log (ATMapp) ou collector.log (Collector)
pub static LOG_NAME: OnceLock<&'static str> = OnceLock::new();

/// Dossier des donnees (stats, cache, config, historique).
/// 1) ATM_DATA  2) "donnees" a cote de l'exe ou dans un dossier parent proche (PC d'Edwin : collector/Collector.exe,
/// src-tauri/target/release/atm-app.exe)  3) %APPDATA%/ATM App (joueurs : jamais dans Program Files).
/// Aucun chemin de compilation dans l'exe.
pub fn init_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("ATM_DATA").map(PathBuf::from).filter(|d| !d.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(&d);
        return d;
    }
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|x| x.to_path_buf()));
    if let Some(c) = exe_dir.as_ref().and_then(|d| d.ancestors().take(4).map(|a| a.join("donnees")).find(|c| c.is_dir())) {
        return c;
    }
    let d = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("ATM App");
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
    let p = path(LOG_NAME.get().copied().unwrap_or("atmapp.log"));
    rotate(&p, 5 * 1024 * 1024);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// Au-dela de `max` octets : x.log -> x.log.1 -> x.log.2 (deux anciens fichiers gardes).
fn rotate(p: &Path, max: u64) {
    if std::fs::metadata(p).map(|m| m.len() <= max).unwrap_or(true) {
        return;
    }
    let old = |n: u32| PathBuf::from(format!("{}.{n}", p.display()));
    let _ = std::fs::rename(old(1), old(2)); // rename remplace la cible existante (MoveFileEx REPLACE_EXISTING)
    let _ = std::fs::rename(p, old(1));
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
    fn rotation_du_journal() {
        let d = std::env::temp_dir().join(format!("atm-rot-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        let p = d.join("x.log");
        for i in 0..3 {
            std::fs::write(&p, vec![b'a' + i; 20]).unwrap();
            super::rotate(&p, 10);
        }
        assert!(!p.exists());
        assert_eq!(std::fs::read(d.join("x.log.1")).unwrap()[0], b'c');
        assert_eq!(std::fs::read(d.join("x.log.2")).unwrap()[0], b'b');
        let _ = std::fs::remove_dir_all(&d);
    }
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
