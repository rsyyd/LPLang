use anyhow::{Context, Result};
use std::path::Path;

use crate::{
    diagnostics::DiagnosticBag, hir::Target, lexer::Lexer, parser::Parser, versioning::VersionInfo,
};

#[derive(Debug, Clone, Default)]
pub struct CompileOptions {
    pub target: Target,
    pub emit_hir: bool,
    pub emit_mir: bool,
    pub check_only: bool,
    pub debug: bool,
}

pub struct CompilerDriver {
    opts: CompileOptions,
    diagnostics: DiagnosticBag,
}

impl CompilerDriver {
    pub fn new(opts: CompileOptions) -> Self {
        Self {
            opts,
            diagnostics: DiagnosticBag::new(),
        }
    }

    pub fn compile_file(&mut self, path: &Path) -> Result<()> {
        let source = std::fs::read_to_string(path)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        self.compile_source(&source, &path.display().to_string())
    }

    pub fn compile_source(&mut self, source: &str, filename: &str) -> Result<()> {
        let mut lexer = Lexer::new(source, filename);
        let tokens = lexer.tokenize();

        let mut parser = Parser::new(tokens, filename, source);
        let ast = parser.parse();
        let mut parse_diagnostics = parser.take_diagnostics();

        if parse_diagnostics.has_errors() {
            parse_diagnostics.add_source(filename, source.to_string());
            parse_diagnostics.emit();
            return Err(anyhow::anyhow!("Parse errors"));
        }

        // TODO: resolver, type checker, and codegen.

        if self.opts.emit_hir {
            println!("HIR not yet implemented");
        }

        if self.opts.check_only {
            println!("OK: {} (parsed {} items)", filename, ast.len());
            return Ok(());
        }

        Err(anyhow::anyhow!(
            "{:?} code generation is not implemented yet",
            self.opts.target
        ))
    }

    pub fn version_info() -> VersionInfo {
        VersionInfo::from_cargo()
    }
}
