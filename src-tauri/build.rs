fn main() {
    // l'interface (ui/) est integree dans l'exe : toute modification doit declencher une recompilation
    println!("cargo:rerun-if-changed=../ui");
    // commandes de l'appli declarees : la fenetre ATM (servie par http://127.0.0.1:7777) a le droit de les appeler
    // (sans cette liste, Tauri refuse toute commande venant d'une page distante)
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
        "is_demo", "js_log", "demo_mode", "ddragon", "augments", "collect_status", "ladder", "draft", "owned", "import_build", "ready", "set_prefs", "can_scroll", "capture", "drag_start", "drag_move", "drag_end", "lock", "toggle_move_cmd", "hide", "quit_cmd", "reset_pos", "next_display", "display_count", "history", "save_game", "me", "overlay_prefs", "set_feature", "set_feature_value", "spectate", "rec_info", "rec_delete", "rec_open_dir", "autostart", "collection", "overlay_cmd",
    ])))
    .expect("erreur de preparation de Tauri");
}
