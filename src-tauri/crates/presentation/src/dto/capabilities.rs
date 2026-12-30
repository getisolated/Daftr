//! Ce que la plateforme permet.

use serde::Serialize;
use ts_rs::TS;

/// Fonctions disponibles sur cette plateforme : l'interface masque les autres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppCapabilitiesDto {
    /// Collections : dossiers et fichiers Markdown du disque.
    pub collections: bool,
    /// Enregistrement d'un export dans un fichier.
    pub export: bool,
    /// Mise à jour intégrée.
    pub updates: bool,
    /// Note rapide : fenêtre au-dessus des autres et son raccourci global.
    pub quick_note: bool,
    /// Lancement au démarrage de l'ordinateur.
    pub launch_at_startup: bool,
    /// Serveur MCP (accès des IA aux notes).
    pub mcp: bool,
    /// Fenêtre que l'on déplace, réduit et ferme.
    pub window_controls: bool,
}

impl AppCapabilitiesDto {
    /// Windows, macOS et Linux.
    pub const DESKTOP: Self = Self {
        collections: true,
        export: true,
        updates: true,
        quick_note: true,
        launch_at_startup: true,
        mcp: true,
        window_controls: true,
    };

    /// Android et iOS.
    pub const MOBILE: Self = Self {
        collections: false,
        export: false,
        updates: false,
        quick_note: false,
        launch_at_startup: false,
        mcp: false,
        window_controls: false,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_renderer_reads_camel_case_names() {
        let json = serde_json::to_value(AppCapabilitiesDto::MOBILE).unwrap();
        assert_eq!(json["quickNote"], false);
        assert_eq!(json["launchAtStartup"], false);
        assert_eq!(json["windowControls"], false);
    }
}
