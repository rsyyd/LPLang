use anyhow::{Context, Result};
use std::path::Path;

use crate::{
    diagnostics::DiagnosticBag, hir::Target, lexer::Lexer, loader, parser::Parser,
    typecheck::TypeChecker, versioning::VersionInfo,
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
        let modules = loader::load_programs(path)?;
        let mut checker = TypeChecker::new();
        let mut item_count = 0;
        for module in &modules {
            checker.check_program(&module.items);
            item_count += module.items.len();
        }
        let diagnostics = checker.into_diagnostics();
        if diagnostics.has_errors() {
            diagnostics.emit();
            let messages: Vec<String> = diagnostics
                .into_vec()
                .iter()
                .map(|d| d.message.clone())
                .collect();
            return Err(anyhow::anyhow!("Type errors:\n{}", messages.join("\n")));
        }

        if self.opts.check_only {
            println!("OK: {} (checked {} items)", path.display(), item_count);
            return Ok(());
        }

        Err(anyhow::anyhow!(
            "{:?} code generation is not implemented yet",
            self.opts.target
        ))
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

        let mut checker = TypeChecker::new();
        checker.check_program(&ast);
        let diagnostics = checker.into_diagnostics();
        if diagnostics.has_errors() {
            diagnostics.emit();
            let messages: Vec<String> = diagnostics
                .into_vec()
                .iter()
                .map(|d| d.message.clone())
                .collect();
            return Err(anyhow::anyhow!("Type errors:\n{}", messages.join("\n")));
        }

        // TODO: resolver, and codegen.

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
