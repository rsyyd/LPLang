#![deny(unsafe_code)]

//! LPLang Bytecode VM

pub mod bytecode;
pub mod compile;
pub mod eval;
pub mod gc;
pub mod loader;
pub mod runtime;
pub mod vm;

use anyhow::Result;
use lplang_compiler::ast::{AstNode, Item};
use std::path::Path;

/// VM configuration.
#[derive(Debug, Clone)]
pub struct VmConfig {
    pub stack_size: usize,
    pub heap_size: usize,
    pub gc_threshold: usize,
}

impl Default for VmConfig {
    fn default() -> Self {
        Self {
            stack_size: 1024 * 1024,     // 1MB
            heap_size: 64 * 1024 * 1024, // 64MB
            gc_threshold: 1024 * 1024,   // 1MB
        }
    }
}

/// Loads a `.lp` file (with imports), compiles it to bytecode, and executes
/// it on the stack-machine VM.
pub fn run_path(path: &Path) -> Result<()> {
    vm::run_path(path)
}

/// Executes a file with the tree-walk interpreter instead of the bytecode VM.
pub fn run_tree_path(path: &Path) -> Result<()> {
    let modules = loader::load_programs(path)?;
    let programs: Vec<Vec<AstNode<Item>>> =
        modules.into_iter().map(|module| module.items).collect();
    eval::Interpreter::new()
        .run_programs(&programs)
        .map_err(|err| anyhow::anyhow!(err.to_string()))
}

/// Virtual machine instance.
pub struct Vm {
    _config: VmConfig,
    // TODO: registers, stack, heap, gc
}

impl Vm {
    pub fn new(config: VmConfig) -> Self {
        Self { _config: config }
    }

    /// Execute bytecode from file.
    pub fn run_file(&mut self, path: &Path) -> Result<i32> {
        let bytecode = std::fs::read(path)?;
        self.run_bytecode(&bytecode)
    }

    /// Execute bytecode from memory.
    pub fn run_bytecode(&mut self, _bytecode: &[u8]) -> Result<i32> {
        // TODO: implement interpreter
        unimplemented!("VM not yet implemented")
    }

    /// Start REPL.
    pub fn repl(&mut self) -> Result<()> {
        unimplemented!("REPL not yet implemented")
    }
}
