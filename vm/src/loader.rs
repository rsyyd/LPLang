//! Execution entry points that reuse the compiler's module loader.

use anyhow::Result;
use lplang_compiler::ast::{AstNode, Item};
use std::path::Path;

pub use lplang_compiler::loader::load_programs;

/// Loads a `.lp` file (with imports) and executes it with the Stage 0
/// tree-walk interpreter.
pub fn run_path(path: &Path) -> Result<()> {
    let modules = load_programs(path)?;
    let programs: Vec<Vec<AstNode<Item>>> =
        modules.into_iter().map(|module| module.items).collect();
    crate::eval::Interpreter::new()
        .run_programs(&programs)
        .map_err(|err| anyhow::anyhow!(err.to_string()))
}
