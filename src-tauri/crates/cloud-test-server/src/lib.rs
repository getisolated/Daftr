//! Serveur cloud de test : le contrat de `docs/sync/contrat-cloud.md`, en mémoire.
//!
//! Sert aux tests automatiques et aux essais sur une machine. Il perd tout à l'arrêt, n'écoute
//! que sur l'adresse de bouclage et ne limite pas les requêtes : jamais livré ni exposé.

mod http;
mod routes;
mod state;
mod traffic;

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};

use anyhow::Context;
use cloud_protocol::messages::Limits;
use cloud_protocol::{AccessToken, ServerAddress};
use platform::sync::lock;
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use routes::App;
use state::State;

/// Réglages du serveur de test.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// Limites annoncées et appliquées.
    pub limits: Limits,
    /// Taille visée d'une page de `changes`.
    pub page_bytes: usize,
    /// Octets d'objets par coffre, sans limite par défaut.
    pub quota: Option<usize>,
    /// Garde une copie de tout ce qui est reçu (voir [`TestServer::received`]).
    pub record: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            limits: Limits {
                object: 11 * 1024 * 1024,
                request: 16 * 1024 * 1024,
                items: 500,
            },
            page_bytes: 4 * 1024 * 1024,
            quota: None,
            record: false,
        }
    }
}

/// Copie de l'état d'un serveur, à restaurer plus tard.
pub struct Backup(State);

/// Un serveur en marche, arrêté quand il est abandonné.
pub struct TestServer {
    address: SocketAddr,
    tokens: Vec<AccessToken>,
    app: App,
    task: JoinHandle<()>,
}

impl TestServer {
    /// Démarre un serveur de deux comptes sur `port` (`0` : un port libre).
    pub async fn start(port: u16, config: Config) -> anyhow::Result<Self> {
        let tokens = vec![new_token()?, new_token()?];
        let app = App {
            state: Arc::new(Mutex::new(State::new(config, &tokens))),
            traffic: Arc::default(),
            config,
        };
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
            .await
            .with_context(|| format!("écoute impossible sur le port {port}"))?;
        let address = listener.local_addr()?;
        let router = routes::router(app.clone());
        let task = tokio::spawn(async move {
            // `serve` ne rend la main que sur une erreur d'écoute, visible des clients
            let _ = axum::serve(listener, router).await;
        });
        Ok(Self {
            address,
            tokens,
            app,
            task,
        })
    }

    /// Adresse à configurer dans l'application.
    pub fn address(&self) -> anyhow::Result<ServerAddress> {
        Ok(ServerAddress::parse(&format!("http://{}", self.address))?)
    }

    /// Jeton d'installation de chaque compte.
    pub fn setup_tokens(&self) -> &[AccessToken] {
        &self.tokens
    }

    /// Le serveur a reçu ces octets, dans une adresse, un en-tête ou un corps. Demande
    /// [`Config::record`].
    pub fn received(&self, needle: &[u8]) -> bool {
        self.app.traffic.contains(needle)
    }

    /// Copie l'état actuel.
    pub fn backup(&self) -> Backup {
        Backup(lock(&self.app.state).clone())
    }

    /// Revient à une copie et renouvelle les `epoch`, comme l'exige le contrat.
    pub fn restore(&self, backup: Backup) -> anyhow::Result<()> {
        let mut state = backup.0;
        state
            .renew_epochs()
            .map_err(|_| anyhow::anyhow!("aléa du système indisponible"))?;
        *lock(&self.app.state) = state;
        Ok(())
    }

    /// Attend l'arrêt du serveur, qui n'arrive que sur une erreur d'écoute.
    pub async fn wait(mut self) {
        // Une tâche interrompue est un arrêt comme un autre
        let _ = (&mut self.task).await;
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn new_token() -> anyhow::Result<AccessToken> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|error| anyhow::anyhow!("aléa du système indisponible : {error}"))?;
    Ok(AccessToken::from_bytes(&bytes))
}
