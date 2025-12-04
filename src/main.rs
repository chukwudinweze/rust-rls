// src/main.rs
use colored::Colorize;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

fn main() {
    let args: Vec<String> = env::args().collect();

    // Parse command-line options
    let mut show_hidden = false;
    let mut paths = Vec::new();

    for arg in args.iter().skip(1) {
        if arg == "-a" || arg == "--all" {
            show_hidden = true;
        } else if arg == "-h" || arg == "--help" {
            print_help();
            return;
        } else if arg.starts_with('-') {
            eprintln!("{}", format!("rls: unknown option: {}", arg).red().bold());
            eprintln!("Try 'rls --help' for more information.");
            return;
        } else {
            paths.push(arg.as_str());
        }
    }

    // Default to current directory if no path given
    if paths.is_empty() {
        paths.push(".");
    }

    for path in paths {
        list_directory(path, show_hidden);
    }
}

fn print_help() {
    println!("{}", "rls - A beautiful ls alternative in Rust".bold());
    println!("\n{}", "USAGE:".bold());
    println!("    rls [OPTIONS] [PATH]...");
    println!("\n{}", "OPTIONS:".bold());
    println!("    -a, --all     Show hidden files (starting with '.')");
    println!("    -h, --help    Display this help message");
    println!("\n{}", "EXAMPLES:".bold());
    println!("    rls           List current directory");
    println!("    rls /tmp      List /tmp directory");
    println!("    rls -a        List current directory including hidden files");
}

fn list_directory(path: &str, show_hidden: bool) {
    let entries = match fs::read_dir(path) {
        Ok(e) => e,
        Err(e) => {
            eprintln!(
                "{}",
                format!("rls: cannot access '{}': {}", path, e).red().bold()
            );
            return;
        }
    };

    // Collect entries into a vector for sorting
    let mut items: Vec<_> = entries
        .filter_map(|entry_result| {
            let entry = entry_result.ok()?;
            let metadata = entry.metadata().ok()?;
            let name = entry.file_name();
            let name_str = name.to_string_lossy().to_string();

            // Skip hidden files if not requested
            if !show_hidden && name_str.starts_with('.') {
                return None;
            }

            Some((entry.path(), name_str, metadata))
        })
        .collect();

    // Sort: directories first, then alphabetically
    items.sort_by(|a, b| {
        let a_is_dir = a.2.is_dir();
        let b_is_dir = b.2.is_dir();

        match (a_is_dir, b_is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.1.to_lowercase().cmp(&b.1.to_lowercase()),
        }
    });

    // Display entries
    for (_, name_str, metadata) in items {
        display_entry(&name_str, &metadata);
    }
}

fn display_entry(name: &str, metadata: &fs::Metadata) {
    // Permissions string
    let perm = permissions(metadata);

    // Human readable size
    let size_str = if metadata.is_dir() {
        "dir".to_string()
    } else {
        human_size(metadata.len())
    };

    // Last modified time
    let time_str = modified_time(metadata);

    // Color the name based on type
    let name_colored = if metadata.is_dir() {
        name.blue().bold()
    } else if is_executable(metadata) {
        name.green().bold()
    } else if metadata.len() > 100_000 {
        name.yellow()
    } else {
        name.normal()
    };

    // Print the formatted line
    println!(
        "{}  {:>8}  {}  {}",
        perm.magenta(),
        size_str.cyan(),
        time_str.dimmed(),
        name_colored
    );
}

// ─────────────────────────────────────────────────────────────────────────────
// Helper functions
// ─────────────────────────────────────────────────────────────────────────────

fn human_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    const TB: u64 = GB * 1024;

    if bytes >= TB {
        format!("{:.1}T", bytes as f64 / TB as f64)
    } else if bytes >= GB {
        format!("{:.1}G", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1}M", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1}K", bytes as f64 / KB as f64)
    } else {
        format!("{bytes}B")
    }
}

#[cfg(unix)]
fn permissions(metadata: &fs::Metadata) -> String {
    let perm = metadata.permissions();
    let m = perm.mode();

    let u = triplet(m >> 6);
    let g = triplet(m >> 3);
    let o = triplet(m);

    let kind = if metadata.is_dir() {
        'd'
    } else if metadata.is_symlink() {
        'l'
    } else {
        '-'
    };

    format!("{kind}{u}{g}{o}")
}

#[cfg(not(unix))]
fn permissions(metadata: &fs::Metadata) -> String {
    let kind = if metadata.is_dir() { 'd' } else { '-' };

    let readonly = metadata.permissions().readonly();
    let perms = if readonly { "r--r--r--" } else { "rw-rw-rw-" };

    format!("{kind}{perms}")
}

fn triplet(bits: u32) -> &'static str {
    match bits & 0b111 {
        0 => "---",
        1 => "--x",
        2 => "-w-",
        3 => "-wx",
        4 => "r--",
        5 => "r-x",
        6 => "rw-",
        7 => "rwx",
        _ => "???",
    }
}

#[cfg(unix)]
fn is_executable(metadata: &fs::Metadata) -> bool {
    let mode = metadata.permissions().mode();
    mode & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_metadata: &fs::Metadata) -> bool {
    false
}

fn modified_time(metadata: &fs::Metadata) -> String {
    let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);

    let secs = modified
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    if secs == 0 {
        return "unknown".to_string();
    }

    // Simple formatting without chrono dependency
    let datetime = chrono::DateTime::from_timestamp(secs, 0)
        .map(|t| t.with_timezone(&chrono::Local))
        .unwrap_or_else(|| chrono::Local::now());

    datetime.format("%Y-%m-%d %H:%M").to_string()
}
