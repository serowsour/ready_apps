use std::fs;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryInfo {
    pub total_bytes: u64,
    pub available_bytes: u64,
}

impl MemoryInfo {
    pub fn available_ratio(&self) -> Option<f64> {
        (self.total_bytes > 0).then(|| self.available_bytes as f64 / self.total_bytes as f64)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SystemSnapshot {
    pub os_name: String,
    pub kernel: String,
    pub architecture: String,
    pub load_average: Option<[f64; 3]>,
    pub memory: Option<MemoryInfo>,
}

pub fn parse_meminfo(contents: &str) -> Option<MemoryInfo> {
    let mut total_kib = None;
    let mut available_kib = None;

    for line in contents.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let amount = value
            .split_whitespace()
            .next()
            .and_then(|value| value.parse::<u64>().ok());

        match key.trim() {
            "MemTotal" => total_kib = amount,
            "MemAvailable" => available_kib = amount,
            _ => {}
        }
    }

    let total_bytes = total_kib?.checked_mul(1024)?;
    let available_bytes = available_kib?.checked_mul(1024)?;
    if total_bytes == 0 || available_bytes > total_bytes {
        return None;
    }

    Some(MemoryInfo {
        total_bytes,
        available_bytes,
    })
}

pub fn parse_load_average(contents: &str) -> Option<[f64; 3]> {
    let values: Vec<f64> = contents
        .split_whitespace()
        .take(3)
        .map(str::parse::<f64>)
        .collect::<Result<_, _>>()
        .ok()?;
    if values.len() != 3
        || values
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
    {
        return None;
    }
    Some([values[0], values[1], values[2]])
}

pub fn parse_os_release(contents: &str) -> String {
    for line in contents.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key == "PRETTY_NAME" {
            return value.trim().trim_matches('"').to_owned();
        }
    }
    "Linux".to_owned()
}

pub fn collect_snapshot() -> SystemSnapshot {
    let os_name = fs::read_to_string("/etc/os-release")
        .map(|contents| parse_os_release(&contents))
        .unwrap_or_else(|_| "Linux".to_owned());
    let load_average = fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|contents| parse_load_average(&contents));
    let memory = fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|contents| parse_meminfo(&contents));

    SystemSnapshot {
        os_name,
        kernel: std::env::consts::OS.to_owned() + " " + &kernel_release(),
        architecture: std::env::consts::ARCH.to_owned(),
        load_average,
        memory,
    }
}

fn kernel_release() -> String {
    fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|value| value.trim().to_owned())
        .unwrap_or_else(|_| "unknown".to_owned())
}

pub fn recommendations(snapshot: &SystemSnapshot) -> Vec<String> {
    let mut advice = Vec::new();

    match &snapshot.memory {
        Some(memory) if memory.available_ratio().is_some_and(|ratio| ratio < 0.10) => {
            advice.push(
                "La memoria disponibile è bassa. Controlla le applicazioni aperte prima di intervenire."
                    .to_owned(),
            );
        }
        Some(_) => advice
            .push("La memoria non mostra una pressione critica dai dati disponibili.".to_owned()),
        None => advice.push("Non è stato possibile leggere i dati della memoria.".to_owned()),
    }

    match snapshot.load_average {
        Some(load) if load[0] > 4.0 => {
            advice.push(
                "Il carico recente è elevato. Controlla quali attività stanno lavorando."
                    .to_owned(),
            );
        }
        Some(_) => advice
            .push("Il carico medio non segnala un valore elevato in questa lettura.".to_owned()),
        None => advice.push("Il carico medio non è disponibile.".to_owned()),
    }

    advice.push(
        "Ready Optimizer è in sola lettura: non termina processi, non disabilita servizi e non elimina file."
            .to_owned(),
    );
    advice
}

pub fn format_report(snapshot: &SystemSnapshot) -> String {
    let memory = snapshot
        .memory
        .as_ref()
        .map(|value| {
            format!(
                "{:.1} GiB disponibili su {:.1} GiB",
                value.available_bytes as f64 / 1024_f64.powi(3),
                value.total_bytes as f64 / 1024_f64.powi(3)
            )
        })
        .unwrap_or_else(|| "Non disponibile".to_owned());
    let load = snapshot
        .load_average
        .map(|values| format!("{:.2} / {:.2} / {:.2}", values[0], values[1], values[2]))
        .unwrap_or_else(|| "Non disponibile".to_owned());

    format!(
        "Sistema: {}\nKernel: {}\nArchitettura: {}\nMemoria: {}\nCarico medio (1/5/15 min): {}",
        snapshot.os_name, snapshot.kernel, snapshot.architecture, memory, load
    )
}

#[cfg(test)]
mod tests {
    use super::{
        MemoryInfo, SystemSnapshot, format_report, parse_load_average, parse_meminfo,
        parse_os_release, recommendations,
    };

    #[test]
    fn parses_meminfo_without_assuming_field_order() {
        let parsed =
            parse_meminfo("MemAvailable: 512000 kB\nBuffers: 100 kB\nMemTotal: 1024000 kB\n");
        assert_eq!(
            parsed,
            Some(MemoryInfo {
                total_bytes: 1_048_576_000,
                available_bytes: 524_288_000,
            })
        );
    }

    #[test]
    fn rejects_inconsistent_memory_values() {
        assert!(parse_meminfo("MemTotal: 100 kB\nMemAvailable: 200 kB\n").is_none());
        assert_eq!(
            parse_meminfo("\nMemTotal: 100 kB\nMemAvailable: 50 kB\n"),
            Some(MemoryInfo {
                total_bytes: 102_400,
                available_bytes: 51_200,
            })
        );
    }

    #[test]
    fn parses_only_the_three_load_averages() {
        assert_eq!(
            parse_load_average("0.12 0.34 0.56 2/100 1234"),
            Some([0.12, 0.34, 0.56])
        );
        assert!(parse_load_average("bad 0.3 0.4").is_none());
    }

    #[test]
    fn parses_os_release_as_data_not_shell() {
        assert_eq!(
            parse_os_release("NAME=Example\nPRETTY_NAME=\"Ready OS\"\n"),
            "Ready OS"
        );
        assert_eq!(parse_os_release("NAME=Example\n"), "Linux");
    }

    #[test]
    fn recommendations_never_offer_process_termination() {
        let snapshot = SystemSnapshot {
            os_name: "Ready OS".to_owned(),
            kernel: "Linux test".to_owned(),
            architecture: "x86_64".to_owned(),
            load_average: Some([0.2, 0.3, 0.4]),
            memory: Some(MemoryInfo {
                total_bytes: 100,
                available_bytes: 5,
            }),
        };
        let report = recommendations(&snapshot).join("\n");
        assert!(report.contains("memoria disponibile è bassa"));
        assert!(!report.contains("kill"));
        assert!(!report.contains("termina processi"));
        assert!(report.contains("sola lettura"));
        assert!(format_report(&snapshot).contains("Ready OS"));
    }
}
