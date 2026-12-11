//! `content-check`: validates all content data and language files without
//! starting the game. Exit code 0 = no errors, 1 = errors found.
//!
//! Usage: `content-check [--root <dir>] [--strict-assets] [--json]`

use content::{ContentSet, LoadOptions};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut root = content::repo_root();
    let mut options = LoadOptions::default();
    let mut json = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--root" => root = PathBuf::from(args.next().unwrap_or_default()),
            "--strict-assets" => options.strict_assets = true,
            "--json" => json = true,
            other => {
                eprintln!(
                    "unknown argument {other}; usage: content-check [--root <dir>] [--strict-assets] [--json]"
                );
                return ExitCode::from(2);
            }
        }
    }

    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut required: BTreeSet<String> = protocol::RejectCode::ALL
        .iter()
        .map(|c| c.message_key())
        .collect();
    required.extend(l10n::code_keys());
    required.extend(protocol::chain::text_keys());

    let mut checksum = None;
    match ContentSet::load(&root, &options) {
        Ok(loaded) => {
            required.extend(loaded.content.text_keys());
            warnings.extend(loaded.warnings.iter().map(ToString::to_string));
            checksum = Some(loaded.content.checksum());
        }
        Err(errs) => errors.extend(errs.iter().map(ToString::to_string)),
    }

    let report = l10n::check_locales(&root.join("locales"), &required, &["ui-"]);
    for i in &report.errors {
        errors.push(format_l10n(i, "error"));
    }
    for i in &report.warnings {
        warnings.push(format_l10n(i, "warning"));
    }

    if json {
        let out = serde_json::json!({
            "ok": errors.is_empty(),
            "content_checksum": checksum.map(|c| format!("{c:016x}")),
            "errors": errors,
            "warnings": warnings,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
    } else {
        for w in &warnings {
            println!("{w}");
        }
        for e in &errors {
            println!("{e}");
        }
        match checksum {
            Some(c) if errors.is_empty() => {
                println!(
                    "content-check: ok, {} warnings, content checksum {c:016x}",
                    warnings.len()
                )
            }
            _ => println!(
                "content-check: {} errors, {} warnings",
                errors.len(),
                warnings.len()
            ),
        }
    }
    if errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn format_l10n(i: &l10n::Issue, severity: &str) -> String {
    let file = i
        .file
        .as_ref()
        .map(|f| f.display().to_string())
        .unwrap_or_else(|| format!("locales/{}", i.lang));
    format!("{severity}: {file}: {}", i.message)
}
