use readyos_system::{collect_snapshot, format_report, recommendations};
use std::process::Command;

fn usage() {
    println!("Ready OS command line");
    println!();
    println!("Usage:");
    println!("  ready status     Show a read-only system summary");
    println!("  ready doctor     Show advisory checks");
    println!("  ready -S <package>  Search for a Ready OS application in Ready Store");
    println!("  ready version    Show the CLI version");
    println!("  ready help       Show this help");
}

fn run(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("-S") | Some("--search") => {
            let Some(package) = args.get(1).filter(|value| valid_package_name(value)) else {
                eprintln!("Usage: ready -S <package>");
                return 2;
            };
            if args.len() != 2 {
                eprintln!("Usage: ready -S <package>");
                return 2;
            }
            match Command::new("ready-app-store")
                .arg("--search")
                .arg(package)
                .spawn()
            {
                Ok(_) => 0,
                Err(error) => {
                    eprintln!("Could not open Ready Store: {error}");
                    1
                }
            }
        }
        Some("status") => {
            println!("{}", format_report(&collect_snapshot()));
            0
        }
        Some("doctor") => {
            let snapshot = collect_snapshot();
            println!("{}", format_report(&snapshot));
            println!();
            println!("Recommended checks:");
            for recommendation in recommendations(&snapshot) {
                println!("- {recommendation}");
            }
            0
        }
        Some("version") | Some("--version") | Some("-V") => {
            println!("ready {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("help") | Some("--help") | Some("-h") | None => {
            usage();
            0
        }
        Some(command) => {
            eprintln!("Unknown command: {command}");
            usage();
            2
        }
    }
}

fn valid_package_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.+".contains(&byte))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&args));
}

#[cfg(test)]
mod tests {
    use super::{run, valid_package_name};

    #[test]
    fn help_and_version_are_successful() {
        assert_eq!(run(&["help".to_owned()]), 0);
        assert_eq!(run(&["version".to_owned()]), 0);
    }

    #[test]
    fn package_names_are_validated_before_store_handoff() {
        assert!(valid_package_name("ready-gallery"));
        assert!(valid_package_name("ready_calc"));
        assert!(!valid_package_name("../pacman.conf"));
        assert!(!valid_package_name("--unsafe"));
        assert!(!valid_package_name(""));
    }

    #[test]
    fn install_search_requires_one_package_name() {
        assert_eq!(run(&["-S".to_owned()]), 2);
        assert_eq!(run(&["-S".to_owned(), "../unsafe".to_owned()]), 2);
    }

    #[test]
    fn unknown_commands_return_usage_error() {
        assert_eq!(run(&["format-disk".to_owned()]), 2);
    }
}
