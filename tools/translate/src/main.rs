mod check;
#[path = "../../coded.rs"]
mod coded;
mod common;
mod images;
mod reviews;
mod translate;
mod verify;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// Resolve glossary: error if not provided and not explicitly disabled.
fn resolve_glossary(glossary: Option<PathBuf>, no_glossary: bool) -> Option<PathBuf> {
    if no_glossary {
        eprintln!("Glossary explicitly disabled.");
        return None;
    }
    let path = glossary.unwrap_or_else(|| PathBuf::from("glossary.md"));
    if !path.exists() {
        eprintln!(
            "Error: glossary not found at '{}'. Provide --glossary <path> or pass --no-glossary to proceed without one.",
            path.display()
        );
        std::process::exit(1);
    }
    eprintln!("Using glossary: {}", path.display());
    Some(path)
}

#[derive(Parser)]
#[command(
    name = "translate-nachlass",
    about = "Translate Wittgenstein Nachlass markdown files"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Translate document files and assemble works (using ollama)
    Translate {
        /// Input directory containing German markdown files
        #[arg(long, default_value = "../../md")]
        input: PathBuf,

        /// Output directory for translated files
        #[arg(long, default_value = "../../md-en")]
        output: PathBuf,

        /// Ollama model name
        #[arg(long, default_value = "translategemma:27b")]
        model: String,

        /// Ollama API base URL
        #[arg(long, default_value = "http://localhost:11434")]
        ollama_url: String,

        /// Path to a glossary file (defaults to glossary.md)
        #[arg(long)]
        glossary: Option<PathBuf>,

        /// Proceed without a glossary
        #[arg(long)]
        no_glossary: bool,

        /// Log prompts, German text, and translations to stderr
        #[arg(long)]
        verbose: bool,

        /// Skip verification and fixing of already-translated documents (still detects changed remarks)
        #[arg(long)]
        no_verify: bool,

        /// Sync images, mechanical fixes, headings, overrides and works without an LLM
        #[arg(long)]
        auto_fix_only: bool,

        /// Ollama context window size in tokens (default 8192)
        #[arg(long, default_value_t = 8192)]
        num_ctx: usize,

        /// Fraction of budget for history vs. new remarks: 0.0 = all new, 1.0 = all history (default 0.5)
        #[arg(long, default_value_t = 0.5)]
        context_ratio: f64,

        /// Allowed emphasis mismatch (number of underscores/asterisks, default 4)
        #[arg(long, default_value_t = 4)]
        emphasis_tolerance: usize,
    },

    /// Verify document translations (including partial files) and check image files
    Verify {
        /// Input directory containing German markdown files
        #[arg(long, default_value = "../../md")]
        input: PathBuf,

        /// Directory containing translated English markdown files
        #[arg(long, default_value = "../../md-en")]
        translated: PathBuf,

        /// Allowed emphasis mismatch (number of underscores/asterisks, default 4)
        #[arg(long, default_value_t = 4)]
        emphasis_tolerance: usize,
    },

    /// Copy the preambles and remark headings of the German documents (which the parser
    /// regenerates) to their English translations; `translate` and `make fix` also do this.
    Migrate {
        /// Input directory containing German markdown files
        #[arg(long, default_value = "../../md")]
        input: PathBuf,

        /// Directory containing translated English markdown files
        #[arg(long, default_value = "../../md-en")]
        translated: PathBuf,
    },

    /// Check translations, images and work selections without an LLM. Needs full Git history.
    Check {
        /// Input directory containing German markdown files
        #[arg(long, default_value = "../../md")]
        input: PathBuf,

        /// Directory containing translated English markdown files
        #[arg(long, default_value = "../../md-en")]
        translated: PathBuf,

        /// Allowed emphasis mismatch (number of underscores/asterisks, default 4)
        #[arg(long, default_value_t = 4)]
        emphasis_tolerance: usize,
    },
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Command::Translate {
            input,
            output,
            model,
            ollama_url,
            glossary,
            no_glossary,
            verbose,
            no_verify,
            auto_fix_only,
            num_ctx,
            context_ratio,
            emphasis_tolerance,
        } => {
            translate::run(&translate::TranslateArgs {
                input,
                output,
                model,
                ollama_url,
                glossary: resolve_glossary(glossary, no_glossary),
                verbose,
                no_verify,
                auto_fix_only,
                num_ctx,
                context_ratio,
                emphasis_tolerance,
            });
        }
        Command::Verify { input, translated, emphasis_tolerance } => {
            let issues = verify::run(&verify::VerifyArgs { input, translated, emphasis_tolerance });
            if !issues.is_empty() {
                std::process::exit(1);
            }
        }
        Command::Migrate { input, translated } => {
            migrate_headings(&input, &translated);
        }
        Command::Check { input, translated, emphasis_tolerance } => {
            check::run(&check::CheckArgs { input, translated, emphasis_tolerance });
        }
    }
}

fn migrate_headings(input: &std::path::Path, translated: &std::path::Path) {
    // `translate` (and so `make fix`) does this on every run; kept as a command of its own.
    let files_updated = common::sync_all_doc_headings(input, translated);
    eprintln!("\nDone. Synced preambles/headings of {} file(s).", files_updated);
}
