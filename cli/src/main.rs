#![forbid(unsafe_code)]

use anyhow::Context;
use clap::{Parser, Subcommand};
use lplang_compiler::hir::Target;
use lplang_compiler::{CompileOptions, CompilerDriver};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "lp", version, about = "LPLang compiler and toolchain")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Typecheck a file
    Check {
        #[arg(value_name = "FILE")]
        file: PathBuf,
    },
    /// Run a file
    Run {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        /// Use the tree-walk interpreter instead of the bytecode VM
        #[arg(long)]
        tree: bool,
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Build a file to a native binary
    Build {
        #[arg(value_name = "FILE")]
        file: PathBuf,
        #[arg(short, long, value_name = "TARGET")]
        target: Option<String>,
        #[arg(short, long)]
        release: bool,
    },
    /// Format code
    Fmt {
        #[arg(value_name = "PATH")]
        path: Option<PathBuf>,
        #[arg(long)]
        check: bool,
    },
    /// Run tests
    Test {
        #[arg(value_name = "FILTER")]
        filter: Option<String>,
    },
    /// Start REPL
    Repl,
    /// Generate documentation
    Doc,
    /// Package manager commands
    Pkg {
        #[command(subcommand)]
        cmd: PkgCmd,
    },
    /// LSP server
    Lsp {
        #[arg(long, default_value = "127.0.0.1:8080")]
        addr: String,
    },
    /// Version info
    Version,
}

#[derive(Subcommand)]
enum PkgCmd {
    /// Initialize new package
    Init { name: Option<String> },
    /// Add dependency
    Add { spec: String },
    /// Remove dependency
    Remove { name: String },
    /// Install dependencies
    Install,
    /// Update dependencies
    Update,
    /// Publish package
    Publish,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Check { file } => {
            let mut driver = CompilerDriver::new(CompileOptions {
                target: Target::Bytecode,
                check_only: true,
                ..Default::default()
            });
            driver.compile_file(&file)?;
        }
        Commands::Run {
            file,
            tree,
            args: _,
        } => {
            if tree {
                lplang_vm::run_tree_path(&file)?;
            } else {
                lplang_vm::run_path(&file)?;
            }
        }
        Commands::Build {
            file,
            target,
            release: _,
        } => {
            let requested = target.as_deref().unwrap_or("native");
            if requested != "native" {
                anyhow::bail!(
                    "target '{requested}' is not implemented; 'native' is the only backend"
                );
            }
            let modules = lplang_compiler::loader::load_programs(&file)?;
            if modules.len() > 1 {
                anyhow::bail!("imports are not supported by the native backend yet");
            }
            let c_code = lplang_compiler::codegen::native::generate(&modules[0].items)
                .map_err(|err| anyhow::anyhow!(err.to_string()))?;

            let stem = file
                .file_stem()
                .and_then(|s| s.to_str())
                .context("output file name has no stem")?
                .to_string();
            let c_path = PathBuf::from(format!("{stem}.c"));
            std::fs::write(&c_path, &c_code)?;

            let cc = ["cc", "gcc", "clang"]
                .iter()
                .find(|c| which(*c))
                .copied()
                .context("no C compiler found (tried cc, gcc, clang)")?;
            let status = std::process::Command::new(cc)
                .args(["-O2", "-o", &stem, &c_path.display().to_string()])
                .status()
                .context("failed to run the C compiler")?;
            if !status.success() {
                anyhow::bail!("C compilation failed");
            }
            println!("Built native binary: {stem}");
        }
        Commands::Fmt { path, check } => {
            let path = path.unwrap_or_else(|| PathBuf::from("."));
            lplang_fmt::format_path(&path, check)?;
        }
        Commands::Test { filter: _ } => {
            // TODO: run tests
            println!("Tests not yet implemented");
        }
        Commands::Repl => {
            println!("REPL not yet implemented");
        }
        Commands::Doc => {
            println!("Doc generation not yet implemented");
        }
        Commands::Pkg { cmd } => match cmd {
            PkgCmd::Init { name: _ } => println!("lpm init not implemented"),
            PkgCmd::Add { spec: _ } => println!("lpm add not implemented"),
            PkgCmd::Remove { name: _ } => println!("lpm remove not implemented"),
            PkgCmd::Install => println!("lpm install not implemented"),
            PkgCmd::Update => println!("lpm update not implemented"),
            PkgCmd::Publish => println!("lpm publish not implemented"),
        },
        Commands::Lsp { addr } => {
            println!("LSP server on {} not implemented", addr);
        }
        Commands::Version => {
            println!("{}", CompilerDriver::version_info().display());
        }
    }

    Ok(())
}

fn which(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
        .unwrap_or(false)
}
