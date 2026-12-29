use readyos_system::{collect_snapshot, format_report, recommendations};

fn usage() {
    println!("Ready OS command line");
    println!();
    println!("Usage:");
    println!("  ready status     Show a read-only system summary");
    println!("  ready doctor     Show advisory checks");
    println!("  ready version    Show the CLI version");
    println!("  ready help       Show this help");
}

fn run(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("status") => {
            println!("{}", format_report(&collect_snapshot()));
            0
        }
        Some("doctor") => {
            let snapshot = collect_snapshot();
            println!("{}", format_report(&snapshot));
            println!();
            println!("Controlli consigliati:");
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
            eprintln!("Comando sconosciuto: {command}");
            usage();
            2
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(run(&args));
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn help_and_version_are_successful() {
        assert_eq!(run(&["help".to_owned()]), 0);
        assert_eq!(run(&["version".to_owned()]), 0);
    }

    #[test]
    fn unknown_commands_return_usage_error() {
        assert_eq!(run(&["format-disk".to_owned()]), 2);
    }
}
