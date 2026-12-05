//! Loads `.lp` programs and their imports.
//!
//! Mirrors `compiler/loader.py`: `import name;` resolves to `name.lp` in the
//! importing file's directory first, then in the repository's `std/`
//! directory. Imported modules are returned before the importing file so a
//! checker or interpreter can process them in dependency order. Import cycles
//! are ignored on the second visit.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::ast::{AstNode, Item, UseItem};
use crate::lexer::Lexer;
use crate::parser::Parser;

pub struct LoadedModule {
    pub filename: String,
    pub source: String,
    pub items: Vec<AstNode<Item>>,
}

pub fn load_programs(entry: &Path) -> Result<Vec<LoadedModule>> {
    let mut loaded = HashSet::new();
    let mut modules = Vec::new();
    load_file(entry, &mut loaded, &mut modules)?;
    Ok(modules)
}

fn load_file(
    path: &Path,
    loaded: &mut HashSet<PathBuf>,
    modules: &mut Vec<LoadedModule>,
) -> Result<()> {
    if !path.exists() {
        bail!("module file not found: '{}'", path.display());
    }
    let absolute = path
        .canonicalize()
        .with_context(|| format!("failed to resolve {}", path.display()))?;
    if !loaded.insert(absolute.clone()) {
        return Ok(());
    }

    let source = std::fs::read_to_string(&absolute)
        .with_context(|| format!("failed to read {}", path.display()))?;
    let filename = path.display().to_string();

    let mut lexer = Lexer::new(&source, &filename);
    let tokens = lexer.tokenize();
    let mut parser = Parser::new(tokens, &filename, &source);
    let items = parser.parse();
    let mut diagnostics = parser.take_diagnostics();
    if diagnostics.has_errors() {
        diagnostics.add_source(&filename, source.clone());
        diagnostics.emit();
        bail!("Parse errors");
    }

    let base_dir = absolute
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    for item in &items {
        if let Item::Use(use_item) = &item.node {
            let name = use_item_name(use_item);
            let candidate = base_dir.join(format!("{name}.lp"));
            let resolved = if candidate.exists() {
                candidate
            } else {
                match find_std_dir() {
                    Some(std_dir) => std_dir.join(format!("{name}.lp")),
                    None => bail!("module '{name}' not found next to {}", path.display()),
                }
            };
            load_file(&resolved, loaded, modules)?;
        }
    }

    modules.push(LoadedModule {
        filename,
        source,
        items,
    });
    Ok(())
}

fn use_item_name(use_item: &UseItem) -> String {
    match use_item {
        UseItem::Simple { name, .. } => name.clone(),
        UseItem::Path { prefix, rest } => format!("{prefix}::{}", use_item_name(rest)),
        other => format!("{other:?}"),
    }
}

/// Finds the repository's `std/` directory by walking up from the working
/// directory and then from the executable's directory.
pub fn find_std_dir() -> Option<PathBuf> {
    if let Ok(from_env) = std::env::var("LPLANG_STD") {
        let candidate = PathBuf::from(from_env);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    for start in [std::env::current_dir().ok(), std::env::current_exe().ok()]
        .into_iter()
        .flatten()
    {
        for ancestor in start.ancestors() {
            let candidate = ancestor.join("std");
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
    }
    None
}
