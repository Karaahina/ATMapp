// Lecteur de touches sans crochet clavier : on lit l'etat des touches (GetAsyncKeyState) toutes les 25 ms.
// Marche meme quand League tourne en administrateur, ne touche pas a la souris et ne bloque aucune touche
// (Ctrl+X continue de couper du texte dans les autres programmes).
// Remplace le script PowerShell de la version Electron : meme comportement, sans processus a part.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// Touche de l'ecart d'or par voie (code de touche virtuelle Windows ; Tab par defaut, reglable).
pub static LANES_KEY: AtomicU32 = AtomicU32::new(0x09);

#[cfg(windows)]
mod sys {
    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(vk: i32) -> i16;
    }
    pub fn down(vk: i32) -> bool {
        unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
    }
}
#[cfg(not(windows))]
mod sys {
    pub fn down(_vk: i32) -> bool {
        false
    }
}

/// Lance la boucle de lecture. `cb` recoit : "CD"/"CU" (Ctrl enfonce/relache), "X", "P", "Q" (Ctrl+Maj+Q),
/// "F6", "F7", "F9", "F10", "SU"/"SD" (defilement : PgUp/PgDn ou Ctrl+haut/bas, repete toutes les 100 ms).
pub fn start(cb: impl Fn(&'static str) + Send + 'static) {
    if !cfg!(windows) {
        return;
    }
    std::thread::spawn(move || {
        let mut prev: HashMap<&'static str, bool> = HashMap::new();
        let mut ctrl_prev: Option<bool> = None;
        let mut cnt: HashMap<&'static str, u32> = HashMap::new();
        loop {
            let ctrl = sys::down(0x11);
            let shift = sys::down(0x10);
            let alt = sys::down(0x12);
            if ctrl_prev != Some(ctrl) {
                ctrl_prev = Some(ctrl);
                cb(if ctrl { "CD" } else { "CU" });
            }
            for (name, vk) in [("X", 0x58), ("P", 0x50), ("Q", 0x51)] {
                let d = sys::down(vk);
                let was = prev.get(name).copied().unwrap_or(false);
                if d && !was && ctrl && !alt {
                    if name == "Q" {
                        if shift {
                            cb("Q");
                        }
                    } else if !shift {
                        cb(name);
                    }
                }
                prev.insert(name, d);
            }
            for (name, vk) in [("F6", 0x75), ("F7", 0x76), ("F9", 0x78), ("F10", 0x79)] {
                let d = sys::down(vk);
                if d && !prev.get(name).copied().unwrap_or(false) {
                    cb(name);
                }
                prev.insert(name, d);
            }
            // Tab (tableau des scores de League) : affiche les ecarts d'or par voie tant que la touche est tenue
            let tab = sys::down(LANES_KEY.load(Ordering::Relaxed) as i32);
            if tab != prev.get("TAB").copied().unwrap_or(false) {
                cb(if tab { "TD" } else { "TU" });
            }
            prev.insert("TAB", tab);
            // Alt+I : suggestion du prochain objet
            let i = sys::down(0x49);
            if i && alt && !ctrl && !prev.get("I").copied().unwrap_or(false) {
                cb("AI");
            }
            prev.insert("I", i);
            for (name, page, arrow) in [("SU", 0x21, 0x26), ("SD", 0x22, 0x28)] {
                if sys::down(page) || (ctrl && sys::down(arrow)) {
                    let n = cnt.get(name).copied().unwrap_or(0);
                    if n % 4 == 0 {
                        cb(name);
                    }
                    cnt.insert(name, n + 1);
                } else {
                    cnt.insert(name, 0);
                }
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    });
}
