//! Variables & Auth engine
//!
//! This module implements the variables system and core authentication for
//! the extension:
//!
//! - [`resolver`]: `{{...}}` placeholder resolution, precedence chain, report
//! - [`environment`]: named environments from `environments.json`/`.env`
//! - [`dynamic`] generators `$guid`, `$timestamp`, `$datetime`, `$randomInt`, `$processEnv`, `$dotenv`
//! - [`response_store`]: per-file `@name = response.body.path` captured values
//! - [`auth`]: `@auth basic|bearer` directives and Authorization header construction
//!
//! See `specs/004-variables-auth/` for the design documents.

pub mod auth;
pub mod dynamic;
pub mod environment;
pub mod resolver;
pub mod response_store;
