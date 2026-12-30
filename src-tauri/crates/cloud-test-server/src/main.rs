//! `cargo run -p cloud-test-server -- [--port 8787]`

use anyhow::{Context, bail};
use cloud_test_server::{Config, TestServer};

const DEFAULT_PORT: u16 = 8787;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let server = TestServer::start(port()?, Config::default()).await?;
    println!("Serveur de test, en mémoire : tout est perdu à l'arrêt.");
    println!("Adresse  : {}", server.address()?);
    for (rank, token) in server.setup_tokens().iter().enumerate() {
        println!("Compte {} : {}", rank + 1, token.as_str());
    }
    server.wait().await;
    Ok(())
}

fn port() -> anyhow::Result<u16> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => Ok(DEFAULT_PORT),
        [flag, port] if flag == "--port" => port.parse().context("port invalide"),
        _ => bail!("usage : cloud-test-server [--port <port>]"),
    }
}
