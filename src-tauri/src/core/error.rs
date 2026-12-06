use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// Erreurs typées renvoyées à l'interface. `code` est stable et traduit côté UI.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Unsupported(String),
    #[error("Plan introuvable ou expiré : relancez l'analyse")]
    PlanNotFound,
    #[error("Opération annulée")]
    Cancelled,
    #[error("Chemin refusé : {0}")]
    PathRejected(String),
    #[error("Droits administrateur requis")]
    ElevationRequired,
    #[error("Élévation refusée ou échouée")]
    ElevationFailed,
    #[error("Délai dépassé")]
    Timeout,
    #[error("Introuvable : {0}")]
    NotFound(String),
    #[error("Entrée invalide : {0}")]
    Invalid(String),
    #[error("Intégrité du moteur non vérifiée : {0}")]
    Integrity(String),
    #[error("Base de données : {0}")]
    Db(#[from] rusqlite::Error),
    #[error("Entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
    #[error("Connexion à GitHub impossible : {0}")]
    Network(String),
    #[error("{0}")]
    Other(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::Unsupported(_) => "unsupported",
            AppError::PlanNotFound => "plan_not_found",
            AppError::Cancelled => "cancelled",
            AppError::PathRejected(_) => "path_rejected",
            AppError::ElevationRequired => "elevation_required",
            AppError::ElevationFailed => "elevation_failed",
            AppError::Timeout => "timeout",
            AppError::NotFound(_) => "not_found",
            AppError::Invalid(_) => "invalid",
            AppError::Integrity(_) => "integrity",
            AppError::Db(_) => "db",
            AppError::Io(_) => "io",
            AppError::Network(_) => "network",
            AppError::Other(_) => "other",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut st = s.serialize_struct("AppError", 2)?;
        st.serialize_field("code", self.code())?;
        st.serialize_field("message", &self.to_string())?;
        st.end()
    }
}

pub type AppResult<T> = Result<T, AppError>;
