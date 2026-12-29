use gtk::glib;
use gtk::prelude::*;
use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, ComboBoxText, Entry, Grid,
    Label, Orientation, PasswordEntry, ScrolledWindow, TextView,
};
use ready_installer_core::{
    DeviceSummary, DiskLayout, FreeSpace, InstallRequest, ReadyOsInstallPlan,
    build_readyos_install_plan, inspect_devices, inspect_disk_layout,
};
use readyos_ui::install_styles;
use std::{
    cell::RefCell,
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    rc::Rc,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
    os::unix::fs::MetadataExt,
    path::PathBuf,
};
use tempfile::NamedTempFile;
use zeroize::Zeroizing;

const APP_ID: &str = "org.readyos.installer";
const ENGINE_PATH: &str = "/usr/bin/ready-installer-engine";

#[derive(Default)]
struct Inventory {
    devices: Vec<DeviceSummary>,
    selected_layout: Option<DiskLayout>,
}

struct RunningInstall {
    child: Child,
    request_file: NamedTempFile,
    receiver: Receiver<String>,
    lines: Vec<String>,
}

fn format_size(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / 1024_f64.powi(3))
}

fn device_label(device: &DeviceSummary) -> String {
    let model = if device.model.is_empty() {
        device.name.clone()
    } else {
        format!("{} · {}", device.name, device.model)
    };
    let status = if device.hosts_current_system {
        " · sistema live"
    } else if device.removable {
        " · rimovibile"
    } else if device.read_only {
        " · sola lettura"
    } else {
        ""
    };
    let identity = if !device.serial.is_empty() {
        format!("serial {}", device.serial)
    } else if !device.wwn.is_empty() {
        format!("WWN {}", device.wwn)
    } else {
        format!("ID {}", device.major_minor)
    };
    format!(
        "{} · {}{} · {} · {}",
        device.path,
        format_size(device.size_bytes),
        status,
        model,
        identity
    )
}

fn free_space_label(space: &FreeSpace) -> String {
    format!(
        "{} liberi · da {}",
        format_size(space.size),
        format_size(space.start)
    )
}

fn selected_space(layout: &DiskLayout, combo: &ComboBoxText) -> Option<FreeSpace> {
    let index = combo.active_id()?.parse::<usize>().ok()?;
    layout.free_spaces.get(index).cloned()
}

fn plan_summary(plan: &ReadyOsInstallPlan, encrypted: bool) -> String {
    let efi = if let Some(path) = &plan.reuse_esp {
        format!("EFI esistente: {path} (verrà riutilizzata senza formattazione)")
    } else {
        let path = plan
            .create_esp
            .as_ref()
            .map(|partition| partition.path.as_str())
            .unwrap_or("non disponibile");
        format!("Nuova EFI FAT32: {path} (1 GiB)")
    };
    let encryption = if encrypted {
        "LUKS2 attivo per la partizione Ready OS"
    } else {
        "Partizione Ready OS non cifrata"
    };
    let partition_table = if plan.create_gpt {
        "Tabella GPT: verrà creata sul disco vuoto selezionato."
    } else {
        "Tabella GPT esistente: verrà mantenuta."
    };
    let efi_note = if plan.create_esp.is_some() && !plan.create_gpt {
        "La partizione EFI preesistente non verrà modificata."
    } else {
        "La nuova partizione EFI verrà creata nello spazio libero selezionato."
    };

    format!(
        "Disco: {} · {}\n{}\n{}\n{}\nRoot Btrfs: {} · {}\nLayout: @, @home, @snapshots, @log, @pkg, @recovery\n{}\nBootloader: GRUB · UEFI\n\nLe altre partizioni e lo spazio non selezionato non vengono formattati.",
        plan.device,
        format_size(plan.disk_size_bytes),
        partition_table,
        efi,
        efi_note,
        plan.root.path,
        format_size(plan.root.size_bytes),
        encryption
    )
}

fn load_layout_for_path(
    path: &str,
    inventory: &Rc<RefCell<Inventory>>,
    free_combo: &ComboBoxText,
    summary: &Label,
) {
    let device = inventory
        .borrow()
        .devices
        .iter()
        .find(|device| device.path == path)
        .cloned();

    let Some(device) = device else {
        inventory.borrow_mut().selected_layout = None;
        free_combo.remove_all();
        summary.set_text("Seleziona un disco disponibile.");
        return;
    };

    match inspect_disk_layout(&device) {
        Ok(layout) => {
            free_combo.remove_all();
            for (index, space) in layout.free_spaces.iter().enumerate() {
                free_combo.append(Some(&index.to_string()), &free_space_label(space));
            }
            if !layout.free_spaces.is_empty() {
                free_combo.set_active(Some(0));
            }
            let message = if layout.current_system_disk {
                "Questo disco contiene il sistema live: non può essere selezionato.".to_owned()
            } else if layout.removable {
                "Supporto rimovibile: non supportato come destinazione.".to_owned()
            } else if layout.read_only {
                "Disco in sola lettura: non può essere usato.".to_owned()
            } else if layout.free_spaces.is_empty() {
                "Non è presente spazio non allocato. Ready Installer non ridimensiona partizioni esistenti."
                    .to_owned()
            } else {
                "Scegli una regione di spazio non allocato. Le partizioni esistenti non vengono ridimensionate."
                    .to_owned()
            };
            inventory.borrow_mut().selected_layout = Some(layout);
            summary.set_text(&message);
        }
        Err(error) => {
            inventory.borrow_mut().selected_layout = None;
            free_combo.remove_all();
            summary.set_text(&format!("Impossibile leggere il layout: {error}"));
        }
    }
}

fn refresh_inventory(
    disk_combo: &ComboBoxText,
    free_combo: &ComboBoxText,
    inventory: &Rc<RefCell<Inventory>>,
    summary: &Label,
) {
    disk_combo.remove_all();
    free_combo.remove_all();
    inventory.borrow_mut().selected_layout = None;

    match inspect_devices() {
        Ok(devices) => {
            inventory.borrow_mut().devices = devices.clone();
            for device in &devices {
                disk_combo.append(Some(&device.path), &device_label(device));
            }
            if let Some(first) = devices.first() {
                disk_combo.set_active_id(Some(&first.path));
                load_layout_for_path(&first.path, inventory, free_combo, summary);
            } else {
                summary.set_text("Nessun disco fisso rilevato.");
            }
        }
        Err(error) => {
            inventory.borrow_mut().devices.clear();
            summary.set_text(&format!("Inventario dischi non disponibile: {error}"));
        }
    }
}

fn update_plan_preview(
    inventory: &Rc<RefCell<Inventory>>,
    free_combo: &ComboBoxText,
    encrypt: &CheckButton,
    summary: &Label,
) -> bool {
    let snapshot = inventory.borrow();
    let Some(layout) = snapshot.selected_layout.as_ref() else {
        summary.set_text("Seleziona un disco valido.");
        return false;
    };
    let Some(space) = selected_space(layout, free_combo) else {
        summary.set_text("Seleziona uno spazio non allocato.");
        return false;
    };

    match build_readyos_install_plan(layout, &space) {
        Ok(plan) => {
            summary.set_text(&plan_summary(&plan, encrypt.is_active()));
            true
        }
        Err(error) => {
            summary.set_text(&format!("Layout non supportato: {error}"));
            false
        }
    }
}

fn request_from_form(
    inventory: &Rc<RefCell<Inventory>>,
    free_combo: &ComboBoxText,
    confirm_disk: &Entry,
    username: &Entry,
    hostname: &Entry,
    timezone: &ComboBoxText,
    locale: &ComboBoxText,
    keyboard: &ComboBoxText,
    password: &PasswordEntry,
    password_confirm: &PasswordEntry,
    encrypt: &CheckButton,
    encryption_password: &PasswordEntry,
    encryption_password_confirm: &PasswordEntry,
    download_consent: &CheckButton,
    final_confirmation: &CheckButton,
) -> Result<InstallRequest, String> {
    if !download_consent.is_active() {
        return Err(
            "Conferma di voler scaricare i pacchetti Arch necessari. Il consumo dati può essere elevato."
                .to_owned(),
        );
    }
    if !final_confirmation.is_active() {
        return Err("Conferma la casella di riepilogo prima di procedere.".to_owned());
    }

    let layout = inventory
        .borrow()
        .selected_layout
        .clone()
        .ok_or_else(|| "Seleziona un disco disponibile.".to_owned())?;
    let space = selected_space(&layout, free_combo)
        .ok_or_else(|| "Seleziona una regione libera.".to_owned())?;

    if confirm_disk.text().trim() != layout.device {
        return Err(format!(
            "Per autorizzare il disco, scrivi esattamente {} nel campo di conferma.",
            layout.device
        ));
    }
    if password.text() != password_confirm.text() {
        return Err("Le due password dell'utente non coincidono.".to_owned());
    }
    if encrypt.is_active() && encryption_password.text() != encryption_password_confirm.text() {
        return Err("Le due passphrase LUKS2 non coincidono.".to_owned());
    }

    let request = InstallRequest {
        expected_layout: layout,
        selected_space: space,
        confirm_disk_path: confirm_disk.text().trim().to_owned(),
        confirm_downloads: download_consent.is_active(),
        username: username.text().trim().to_ascii_lowercase(),
        hostname: hostname.text().trim().to_ascii_lowercase(),
        timezone: timezone
            .active_text()
            .map(|value| value.to_string())
            .ok_or_else(|| "Seleziona un fuso orario.".to_owned())?,
        locale: locale
            .active_text()
            .map(|value| value.to_string())
            .ok_or_else(|| "Seleziona una lingua.".to_owned())?,
        keyboard: keyboard
            .active_id()
            .map(|value| value.to_string())
            .ok_or_else(|| "Seleziona un layout tastiera.".to_owned())?,
        password: password.text().to_string(),
        encryption_passphrase: if encrypt.is_active() {
            Some(encryption_password.text().to_string())
        } else {
            None
        },
    };

    request.validate().map_err(|error| error.to_string())?;
    Ok(request)
}

fn spawn_reader<R: std::io::Read + Send + 'static>(
    reader: R,
    sender: Sender<String>,
    prefix: &'static str,
) {
    thread::spawn(move || {
        for line in BufReader::new(reader).lines().map_while(Result::ok) {
            let _ = sender.send(format!("{prefix}{line}"));
        }
    });
}

fn user_runtime_dir() -> Result<PathBuf, String> {
    let uid = unsafe { libc::geteuid() };
    let expected = PathBuf::from(format!("/run/user/{uid}"));
    let configured = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| "XDG_RUNTIME_DIR is not set; a private runtime directory is required.".to_owned())?;
    if configured != expected {
        return Err("XDG_RUNTIME_DIR does not match the current user's systemd runtime directory.".to_owned());
    }

    let metadata = std::fs::symlink_metadata(&expected)
        .map_err(|error| format!("Could not inspect the private runtime directory: {error}"))?;
    if !metadata.file_type().is_dir()
        || metadata.uid() != uid
        || metadata.mode() & 0o077 != 0
    {
        return Err("The user runtime directory is not private or is not owned by the current user.".to_owned());
    }
    Ok(expected)
}

fn start_privileged_install(
    request: &InstallRequest,
) -> Result<(Child, NamedTempFile, Receiver<String>), String> {
    let runtime_dir = user_runtime_dir()?;
    let mut request_file = tempfile::Builder::new()
        .prefix("readyos-install-")
        .tempfile_in(&runtime_dir)
        .map_err(|error| format!("Could not create the private request: {error}"))?;
    let metadata = request_file
        .as_file()
        .metadata()
        .map_err(|error| format!("Could not inspect the private request: {error}"))?;
    if metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o077 != 0 {
        return Err("The private install request has unsafe ownership or permissions.".to_owned());
    }

    let encoded = Zeroizing::new(
        serde_json::to_vec(request)
            .map_err(|error| format!("Impossibile serializzare la richiesta: {error}"))?,
    );
    request_file
        .write_all(&encoded)
        .and_then(|_| request_file.as_file().sync_all())
        .map_err(|error| format!("Impossibile salvare la richiesta: {error}"))?;

    let mut child = Command::new("pkexec")
        .arg(ENGINE_PATH)
        .arg("--request")
        .arg(request_file.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Impossibile richiedere i privilegi amministrativi: {error}"))?;

    let (sender, receiver) = mpsc::channel();
    if let Some(stdout) = child.stdout.take() {
        spawn_reader(stdout, sender.clone(), "");
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_reader(stderr, sender, "ERRORE: ");
    }

    Ok((child, request_file, receiver))
}

fn build_ui(app: &Application) {
    install_styles();

    let root = GtkBox::new(Orientation::Vertical, 12);
    root.set_margin_top(20);
    root.set_margin_bottom(20);
    root.set_margin_start(20);
    root.set_margin_end(20);

    let title = Label::new(Some("Ready OS Installer"));
    title.add_css_class("title-2");
    title.set_halign(gtk::Align::Start);
    root.append(&title);

    let description = Label::new(Some(
        "Installa Ready OS sul PC. Il programma usa lo spazio non allocato che selezioni e non ridimensiona le partizioni Windows o Linux esistenti.",
    ));
    description.set_wrap(true);
    description.set_halign(gtk::Align::Start);
    description.add_css_class("dim-label");
    root.append(&description);

    let warning = Label::new(Some(
        "Richiede avvio UEFI e disco GPT. Non usare il disco contenente il supporto live. Prima di procedere, fai una copia di sicurezza dei dati importanti.",
    ));
    warning.set_wrap(true);
    warning.set_halign(gtk::Align::Start);
    warning.add_css_class("warning");
    root.append(&warning);

    let form = Grid::builder()
        .column_spacing(12)
        .row_spacing(10)
        .column_homogeneous(false)
        .build();

    let disk_combo = ComboBoxText::new();
    disk_combo.set_hexpand(true);
    let free_combo = ComboBoxText::new();
    free_combo.set_hexpand(true);

    let refresh = Button::with_label("Rileva dischi");
    let username = Entry::new();
    username.set_text("ready");
    username.set_placeholder_text(Some("utente"));
    let hostname = Entry::new();
    hostname.set_text("ready-pc");
    hostname.set_placeholder_text(Some("nome-pc"));

    let timezone = ComboBoxText::new();
    for value in ["Europe/Rome", "Europe/London", "Europe/Berlin", "UTC"] {
        timezone.append_text(value);
    }
    timezone.set_active(Some(0));

    let locale = ComboBoxText::new();
    for value in ["it_IT.UTF-8", "en_US.UTF-8", "en_GB.UTF-8"] {
        locale.append_text(value);
    }
    locale.set_active(Some(0));

    let keyboard = ComboBoxText::new();
    for (id, label) in [
        ("it", "Italiano"),
        ("us", "English US"),
        ("gb", "English UK"),
    ] {
        keyboard.append(Some(id), label);
    }
    keyboard.set_active_id(Some("it"));

    let password = PasswordEntry::new();
    password.set_placeholder_text(Some("Almeno 12 caratteri"));
    let password_confirm = PasswordEntry::new();
    password_confirm.set_placeholder_text(Some("Ripeti password"));

    let encrypt = CheckButton::with_label("Cifra la partizione Ready OS con LUKS2");
    let encryption_password = PasswordEntry::new();
    encryption_password.set_placeholder_text(Some("Passphrase LUKS2"));
    encryption_password.set_sensitive(false);
    let encryption_password_confirm = PasswordEntry::new();
    encryption_password_confirm.set_placeholder_text(Some("Ripeti passphrase LUKS2"));
    encryption_password_confirm.set_sensitive(false);

    let confirm_disk = Entry::new();
    confirm_disk.set_placeholder_text(Some(
        "Scrivi il percorso del disco, ad esempio /dev/nvme0n1",
    ));
    let download_consent = CheckButton::with_label(
        "Accetto di scaricare i pacchetti Arch necessari (il consumo dati può essere elevato).",
    );
    let final_confirmation = CheckButton::with_label(
        "Confermo il disco, lo spazio e le operazioni indicate nel riepilogo.",
    );

    let summary = Label::new(Some("Rileva i dischi per iniziare."));
    summary.set_wrap(true);
    summary.set_halign(gtk::Align::Start);
    summary.add_css_class("card");

    let status = Label::new(Some("Pronto"));
    status.set_wrap(true);
    status.set_halign(gtk::Align::Start);

    let output = TextView::new();
    output.set_editable(false);
    output.set_cursor_visible(false);
    output.set_monospace(true);
    output.set_wrap_mode(gtk::WrapMode::WordChar);
    output.set_vexpand(true);
    output
        .buffer()
        .set_text("I messaggi dell'installazione appariranno qui.");

    let progress_scroll = ScrolledWindow::new();
    progress_scroll.set_vexpand(true);
    progress_scroll.set_min_content_height(120);
    progress_scroll.set_child(Some(&output));

    let install = Button::with_label("Installa Ready OS");
    install.add_css_class("suggested-action");
    install.set_sensitive(false);

    let mut row = 0;
    for (label_text, widget) in [
        (
            "Disco di destinazione",
            disk_combo.clone().upcast::<gtk::Widget>(),
        ),
        (
            "Spazio non allocato",
            free_combo.clone().upcast::<gtk::Widget>(),
        ),
        ("Nome utente", username.clone().upcast::<gtk::Widget>()),
        ("Nome PC", hostname.clone().upcast::<gtk::Widget>()),
        ("Fuso orario", timezone.clone().upcast::<gtk::Widget>()),
        ("Lingua", locale.clone().upcast::<gtk::Widget>()),
        ("Tastiera", keyboard.clone().upcast::<gtk::Widget>()),
        ("Password utente", password.clone().upcast::<gtk::Widget>()),
        (
            "Ripeti password",
            password_confirm.clone().upcast::<gtk::Widget>(),
        ),
        (
            "Conferma disco",
            confirm_disk.clone().upcast::<gtk::Widget>(),
        ),
    ] {
        let label = Label::new(Some(label_text));
        label.set_halign(gtk::Align::Start);
        form.attach(&label, 0, row, 1, 1);
        widget.set_hexpand(true);
        form.attach(&widget, 1, row, 1, 1);
        row += 1;
    }

    let encryption_box = GtkBox::new(Orientation::Vertical, 6);
    encryption_box.append(&encrypt);
    encryption_box.append(&encryption_password);
    encryption_box.append(&encryption_password_confirm);

    let disk_actions = GtkBox::new(Orientation::Horizontal, 8);
    disk_actions.append(&refresh);

    root.append(&form);
    root.append(&disk_actions);
    root.append(&encryption_box);
    root.append(&download_consent);
    root.append(&final_confirmation);

    let summary_title = Label::new(Some("Riepilogo installazione"));
    summary_title.add_css_class("heading");
    summary_title.set_halign(gtk::Align::Start);
    root.append(&summary_title);
    root.append(&summary);
    root.append(&install);
    root.append(&status);
    root.append(&progress_scroll);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("Ready OS Installer")
        .default_width(760)
        .default_height(820)
        .child(&root)
        .build();

    let inventory = Rc::new(RefCell::new(Inventory::default()));
    let running = Rc::new(RefCell::new(None::<RunningInstall>));

    disk_combo.connect_changed({
        let inventory = Rc::clone(&inventory);
        let free_combo = free_combo.clone();
        let summary = summary.clone();
        let install = install.clone();
        let encrypt = encrypt.clone();
        let confirm = final_confirmation.clone();
        move |combo| {
            if let Some(path) = combo.active_id() {
                load_layout_for_path(path.as_str(), &inventory, &free_combo, &summary);
                install.set_sensitive(update_plan_preview(
                    &inventory,
                    &free_combo,
                    &encrypt,
                    &summary,
                ));
                confirm.set_active(false);
            }
        }
    });

    free_combo.connect_changed({
        let inventory = Rc::clone(&inventory);
        let free_combo = free_combo.clone();
        let encrypt = encrypt.clone();
        let summary = summary.clone();
        let install = install.clone();
        let confirm = final_confirmation.clone();
        move |_| {
            install.set_sensitive(update_plan_preview(
                &inventory,
                &free_combo,
                &encrypt,
                &summary,
            ));
            confirm.set_active(false);
        }
    });

    refresh.connect_clicked({
        let disk_combo = disk_combo.clone();
        let free_combo = free_combo.clone();
        let inventory = Rc::clone(&inventory);
        let summary = summary.clone();
        let install = install.clone();
        let encrypt = encrypt.clone();
        move |_| {
            refresh_inventory(&disk_combo, &free_combo, &inventory, &summary);
            install.set_sensitive(update_plan_preview(
                &inventory,
                &free_combo,
                &encrypt,
                &summary,
            ));
        }
    });

    encrypt.connect_toggled({
        let encryption_password = encryption_password.clone();
        let encryption_password_confirm = encryption_password_confirm.clone();
        let inventory = Rc::clone(&inventory);
        let free_combo = free_combo.clone();
        let summary = summary.clone();
        let install = install.clone();
        move |check| {
            encryption_password.set_sensitive(check.is_active());
            encryption_password_confirm.set_sensitive(check.is_active());
            install.set_sensitive(update_plan_preview(
                &inventory,
                &free_combo,
                check,
                &summary,
            ));
        }
    });

    install.connect_clicked({
        let inventory = Rc::clone(&inventory);
        let free_combo = free_combo.clone();
        let confirm_disk = confirm_disk.clone();
        let username = username.clone();
        let hostname = hostname.clone();
        let timezone = timezone.clone();
        let locale = locale.clone();
        let keyboard = keyboard.clone();
        let password = password.clone();
        let password_confirm = password_confirm.clone();
        let encrypt = encrypt.clone();
        let encryption_password = encryption_password.clone();
        let encryption_password_confirm = encryption_password_confirm.clone();
        let download_consent = download_consent.clone();
        let final_confirmation = final_confirmation.clone();
        let status = status.clone();
        let output = output.clone();
        let install_button = install.clone();
        let refresh_button = refresh.clone();
        let disk_combo = disk_combo.clone();
        let free_combo = free_combo.clone();
        let running = Rc::clone(&running);
        move |_| {
            if running.borrow().is_some() {
                return;
            }

            let request = match request_from_form(
                &inventory,
                &free_combo,
                &confirm_disk,
                &username,
                &hostname,
                &timezone,
                &locale,
                &keyboard,
                &password,
                &password_confirm,
                &encrypt,
                &encryption_password,
                &encryption_password_confirm,
                &download_consent,
                &final_confirmation,
            ) {
                Ok(request) => request,
                Err(error) => {
                    status.set_text(&error);
                    return;
                }
            };

            match start_privileged_install(&request) {
                Ok((child, request_file, receiver)) => {
                    *running.borrow_mut() = Some(RunningInstall {
                        child,
                        request_file,
                        receiver,
                        lines: vec!["Richiesta inviata al motore privilegiato.".to_owned()],
                    });
                    output
                        .buffer()
                        .set_text("Richiesta inviata al motore privilegiato.");
                    status.set_text("Installazione in corso. Non spegnere il PC.");
                    password.set_text("");
                    password_confirm.set_text("");
                    encryption_password.set_text("");
                    encryption_password_confirm.set_text("");
                    install_button.set_sensitive(false);
                    refresh_button.set_sensitive(false);
                    disk_combo.set_sensitive(false);
                    free_combo.set_sensitive(false);
                }
                Err(error) => status.set_text(&error),
            }
        }
    });

    let poll_running = Rc::clone(&running);
    let poll_status = status.clone();
    let poll_output = output.clone();
    let poll_install = install.clone();
    let poll_refresh = refresh.clone();
    let poll_disk = disk_combo.clone();
    let poll_free = free_combo.clone();
    glib::timeout_add_local(Duration::from_millis(150), move || {
        let mut active = poll_running.borrow_mut();
        let Some(current) = active.as_mut() else {
            return glib::ControlFlow::Continue;
        };

        while let Ok(line) = current.receiver.try_recv() {
            current.lines.push(line);
            if current.lines.len() > 160 {
                current.lines.remove(0);
            }
        }
        poll_output.buffer().set_text(&current.lines.join("\n"));

        match current.child.try_wait() {
            Ok(Some(exit)) => {
                let _request_kept_until_exit = &current.request_file;
                let success = exit.success();
                active.take();
                if success {
                    poll_status.set_text(
                        "Ready OS è stato installato. Riavvia il PC e rimuovi il supporto live.",
                    );
                    current_set_text(&poll_output, "INSTALLAZIONE COMPLETATA. Riavvia il PC.");
                } else {
                    poll_status.set_text(
                        "Installazione non completata. Il motore ha smontato i volumi, ma le partizioni create non vengono eliminate automaticamente.",
                    );
                }
                poll_install.set_sensitive(true);
                poll_refresh.set_sensitive(true);
                poll_disk.set_sensitive(true);
                poll_free.set_sensitive(true);
            }
            Ok(None) => {}
            Err(error) => {
                poll_status.set_text(&format!("Impossibile verificare il processo: {error}"));
            }
        }
        glib::ControlFlow::Continue
    });

    window.connect_close_request({
        let running = Rc::clone(&running);
        let status = status.clone();
        move |_| {
            if running.borrow().is_some() {
                status.set_text(
                    "L'installazione è in corso. Non chiudere questa finestra e non spegnere il PC.",
                );
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        }
    });

    refresh_inventory(&disk_combo, &free_combo, &inventory, &summary);
    install.set_sensitive(false);
    window.present();
}

fn current_set_text(output: &TextView, message: &str) {
    output.buffer().set_text(message);
}

fn main() {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run();
}

#[cfg(test)]
mod tests {
    use super::{device_label, format_size};
    use ready_installer_core::DeviceSummary;

    #[test]
    fn disk_summary_labels_current_and_removable_devices() {
        let device = DeviceSummary {
            path: "/dev/sda".to_owned(),
            name: "sda".to_owned(),
            model: "Example SSD".to_owned(),
            serial: "SERIAL-EXAMPLE-001".to_owned(),
            wwn: "WWN-EXAMPLE-001".to_owned(),
            major_minor: "8:0".to_owned(),
            size_bytes: 100 * 1024 * 1024 * 1024,
            removable: false,
            read_only: false,
            hosts_current_system: true,
        };
        let line = device_label(&device);
        assert!(line.contains("sistema live"));
        assert!(line.contains("Example SSD"));
        assert!(line.contains("SERIAL-EXAMPLE-001"));
        assert_eq!(format_size(1024 * 1024 * 1024), "1.0 GiB");
    }
}
