//! Native Rust project creation coordinator.
//!
//! Creates new canonical project folders directly on disk and in SQLite without
//! requiring any web server.

mod index_md;
mod native_create;
#[cfg(test)]
mod tests;

use serde_json::Value;

pub fn run(title: &str, preview: bool) -> Result<Value, String> {
    native_create::run_native(title, preview)
}
