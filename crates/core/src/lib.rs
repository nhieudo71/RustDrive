//! Core domain types, validation helpers, authentication primitives, and shared errors.

pub mod auth;
pub mod devices;
pub mod error;
pub mod models;
pub mod nodes;
pub mod shares;
pub mod trash;
pub mod tus;

pub use error::{AppError, DomainError, ErrorResponse};
pub use models::*;
pub use nodes::{validate_node_name, validate_relative_path};
