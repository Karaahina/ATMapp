// ATM - site d'analyse de joueurs League of Legends. Serveur local : http://localhost:7777
// Lancer avec --demo pour des donnees fabriquees (aucune cle Riot necessaire).
#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let port: u16 = args.iter().position(|a| a == "--port").and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok()).unwrap_or(7777);
    atm_site::serve(atm_site::Opts { port, demo: args.iter().any(|a| a == "--demo"), open_browser: !args.iter().any(|a| a == "--no-open"), quiet: false, upstream: None, dir: None }).await;
}
