// Enregistrement des parties (comme l'onglet « Enregistrements » de DPM) avec FFmpeg, s'il est installe.
// Capture de l'ecran par la carte graphique (ddagrab / DXGI) et encodage materiel (NVENC, puis AMF / QuickSync),
// donc presque rien pour le processeur pendant la partie. Video MP4 fragmentee : lisible meme si l'appli est coupee.
// A cote de chaque video, un .json avec le champion, le resultat et les moments forts (kills, morts, objectifs).
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Recorder {
    cur: Mutex<Option<Rec>>,
    starting: std::sync::atomic::AtomicBool, // lancement en cours (FFmpeg met ~1,5 s a demarrer)
    failed: Mutex<Option<Instant>>,          // dernier echec : on ne reessaie pas avant 10 min
}
struct Rec {
    child: Child,
    file: PathBuf,
    started: Instant,
    t0: f64, // temps de jeu au debut de la video
    meta: Value,
}

/// Dossier des videos : Videos\ATM
pub fn dir() -> PathBuf {
    let base = std::env::var("USERPROFILE").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    let d = base.join("Videos").join("ATM");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// ffmpeg.exe : dans « ATM App\outils », installe par winget, ou dans le PATH.
pub fn find_ffmpeg() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = vec![crate::util::path("..").join("outils").join("ffmpeg.exe")];
    if let Ok(l) = std::env::var("LOCALAPPDATA") {
        c.push(PathBuf::from(&l).join("Microsoft").join("WinGet").join("Links").join("ffmpeg.exe"));
    }
    if let Ok(p) = std::env::var("PATH") {
        for d in std::env::split_paths(&p) {
            c.push(d.join("ffmpeg.exe"));
        }
    }
    c.into_iter().find(|p| p.is_file())
}

#[cfg(windows)]
fn no_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}
#[cfg(not(windows))]
fn no_window(_: &mut Command) {}

impl Recorder {
    pub fn new() -> Self {
        Recorder { cur: Mutex::new(None), starting: std::sync::atomic::AtomicBool::new(false), failed: Mutex::new(None) }
    }
    pub fn active(&self) -> bool {
        self.starting.load(std::sync::atomic::Ordering::SeqCst) || self.cur.lock().unwrap().is_some()
    }
    pub fn start(&self, game_time: f64, fps: u32, meta: Value) -> Result<PathBuf, String> {
        use std::sync::atomic::Ordering;
        if self.failed.lock().unwrap().map(|t| t.elapsed() < Duration::from_secs(600)).unwrap_or(false) {
            return Err(String::new()); // echec recent : silencieux
        }
        if self.starting.swap(true, Ordering::SeqCst) {
            return Err(String::new());
        }
        let r = self.start_inner(game_time, fps, meta);
        if r.is_err() {
            *self.failed.lock().unwrap() = Some(Instant::now());
        }
        self.starting.store(false, Ordering::SeqCst);
        r
    }
    /// Lance l'enregistrement. Essaie les encodeurs materiels, puis le processeur en dernier recours.
    fn start_inner(&self, game_time: f64, fps: u32, meta: Value) -> Result<PathBuf, String> {
        if self.cur.lock().unwrap().is_some() {
            return Err("deja en cours".into());
        }
        let ff = find_ffmpeg().ok_or("FFmpeg introuvable : lance installer-ffmpeg.bat")?;
        let name = chrono::Local::now().format("%Y-%m-%d_%Hh%M").to_string();
        let file = dir().join(format!("{name}.mp4"));
        let fps = fps.clamp(15, 60);
        // (filtre, encodeur) du plus leger au plus lourd
        let tries: [(String, Vec<&str>); 4] = [
            (format!("ddagrab=output_idx=0:framerate={fps}"), vec!["-c:v", "h264_nvenc", "-preset", "p4", "-cq", "24"]),
            (format!("ddagrab=output_idx=0:framerate={fps}"), vec!["-c:v", "h264_amf", "-quality", "balanced", "-rc", "cqp", "-qp_i", "24", "-qp_p", "26"]),
            (format!("ddagrab=output_idx=0:framerate={fps}"), vec!["-c:v", "h264_qsv", "-global_quality", "25"]),
            (format!("ddagrab=output_idx=0:framerate={fps},hwdownload,format=bgra"), vec!["-c:v", "libx264", "-preset", "ultrafast", "-crf", "26", "-pix_fmt", "yuv420p"]),
        ];
        for (filter, enc) in tries.iter() {
            let mut cmd = Command::new(&ff);
            cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-filter_complex", filter.as_str()])
                .args(enc)
                .args(["-movflags", "+frag_keyframe+empty_moov+default_base_moof"])
                .arg(&file)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            no_window(&mut cmd);
            let Ok(mut child) = cmd.spawn() else { continue };
            // un encodeur absent fait quitter FFmpeg tout de suite
            std::thread::sleep(Duration::from_millis(1500));
            if let Ok(Some(_)) = child.try_wait() {
                continue;
            }
            crate::util::log(&format!("Enregistrement lance ({}).", enc[1]));
            *self.cur.lock().unwrap() = Some(Rec { child, file: file.clone(), started: Instant::now(), t0: game_time, meta });
            return Ok(file);
        }
        Err("FFmpeg n'a pas pu capturer l'ecran".into())
    }
    /// Arrete proprement (touche « q » envoyee a FFmpeg) et ecrit les moments forts a cote de la video.
    pub fn stop(&self, game: Option<&Value>) {
        let Some(mut r) = self.cur.lock().unwrap().take() else { return };
        if let Some(mut i) = r.child.stdin.take() {
            let _ = i.write_all(b"q\n");
        }
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(6) {
            if let Ok(Some(_)) = r.child.try_wait() {
                break;
            }
            std::thread::sleep(Duration::from_millis(150));
        }
        let _ = r.child.kill();
        let mut meta = r.meta;
        meta["length"] = json!(r.started.elapsed().as_secs());
        if let Some(g) = game {
            meta["marks"] = json!(marks(g, r.t0));
            if let Some(e) = g["events"]["Events"].as_array().and_then(|a| a.iter().find(|e| e["EventName"] == "GameEnd")) {
                meta["result"] = e["Result"].clone();
            }
        }
        let _ = std::fs::write(r.file.with_extension("json"), meta.to_string());
        crate::util::log("Enregistrement termine.");
    }
}

/// Moments forts : kills / morts / assistances du joueur, objectifs, multi-kills (temps dans la video, en secondes).
pub fn marks(g: &Value, t0: f64) -> Vec<Value> {
    let me = g["activePlayer"]["riotIdGameName"].as_str().or(g["activePlayer"]["summonerName"].as_str()).unwrap_or("");
    let me_short = me.split('#').next().unwrap_or(me);
    let is_me = |n: &str| !n.is_empty() && (n == me || n.split('#').next() == Some(me_short));
    let mut out = vec![];
    for e in g["events"]["Events"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        let t = e["EventTime"].as_f64().unwrap_or(0.0) - t0;
        if t < 0.0 {
            continue;
        }
        let killer = e["KillerName"].as_str().unwrap_or("");
        let (kind, label) = match e["EventName"].as_str().unwrap_or("") {
            "ChampionKill" if is_me(killer) => ("kill", format!("Kill sur {}", e["VictimName"].as_str().unwrap_or("?"))),
            "ChampionKill" if is_me(e["VictimName"].as_str().unwrap_or("")) => ("death", format!("Mort ({})", killer)),
            "ChampionKill" if e["Assisters"].as_array().map(|a| a.iter().any(|x| is_me(x.as_str().unwrap_or("")))).unwrap_or(false) => ("assist", "Assistance".to_string()),
            "Multikill" if is_me(killer) => ("multi", format!("Multi-kill x{}", e["KillStreak"].as_i64().unwrap_or(2))),
            "Ace" => ("obj", "Ace".to_string()),
            "DragonKill" => ("obj", format!("Dragon {}", e["DragonType"].as_str().unwrap_or(""))),
            "BaronKill" => ("obj", "Baron".to_string()),
            "HeraldKill" => ("obj", "Héraut".to_string()),
            "TurretKilled" if is_me(killer) => ("obj", "Tour".to_string()),
            _ => continue,
        };
        out.push(json!({ "t": t.round(), "kind": kind, "label": label }));
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn marks_from_events() {
        let g = serde_json::json!({ "activePlayer": { "riotIdGameName": "Moi#EUW" }, "events": { "Events": [
            { "EventName": "ChampionKill", "KillerName": "Moi", "VictimName": "Zed", "EventTime": 300.0, "Assisters": [] },
            { "EventName": "ChampionKill", "KillerName": "Zed", "VictimName": "Moi", "EventTime": 400.0, "Assisters": [] },
            { "EventName": "DragonKill", "KillerName": "Moi", "DragonType": "Fire", "EventTime": 500.0 } ] } });
        let m = super::marks(&g, 60.0);
        assert_eq!(m.len(), 3);
        assert_eq!(m[0]["t"], 240.0);
        assert_eq!(m[0]["kind"], "kill");
        assert_eq!(m[1]["kind"], "death");
    }
}
