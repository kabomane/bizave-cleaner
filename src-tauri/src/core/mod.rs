//! Types et services transverses du Core : erreurs typées, tâches, contrat de données.
pub mod error;
pub mod jobs;
pub mod types;

pub use error::{AppError, AppResult};
pub use jobs::{JobContext, JobRegistry};
