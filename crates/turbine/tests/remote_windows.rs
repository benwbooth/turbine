//! A window on a Windows host over SSH (Windows' own OpenSSH server).
//! Runs only with `TURBINE_TEST_WINDOWS_HOST=me@box` (a key it can use
//! without asking); it works in a folder of its own in the host's temp
//! folder and removes it.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use turbine::workbench::Workbench;
use turbine_ui::{App, Event, Surface};

fn screen(wb: &mut Workbench) -> String {
    let mut s = Surface::new(120, 36);
    wb.render(&mut s);
    s.to_text()
}

fn wait(wb: &mut Workbench, what: &str, secs: u64, mut f: impl FnMut(&mut Workbench) -> bool) {
    let start = Instant::now();
    while !f(wb) {
        wb.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(10));
        assert!(start.elapsed() < Duration::from_secs(secs), "timed out waiting for {what}:\n{}", screen(wb));
    }
}

fn req(wb: &mut Workbench, cmd: serde_json::Value) {
    let (tx, rx) = std::sync::mpsc::channel();
    wb.request(cmd, tx);
    let start = Instant::now();
    loop {
        if rx.try_recv().is_ok() {
            return;
        }
        wb.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(5));
        assert!(start.elapsed() < Duration::from_secs(30), "no answer");
    }
}

#[test]
fn a_window_on_a_windows_host() {
    let Ok(host) = std::env::var("TURBINE_TEST_WINDOWS_HOST") else {
        eprintln!("TURBINE_TEST_WINDOWS_HOST not set: skipped");
        return;
    };
    // The project, made there first.
    let h = turbine_host::Host::connect(&host).unwrap();
    assert!(h.is_windows());
    let dir = h.home().join(format!("AppData/Local/Temp/turbine-wb-{}", std::process::id()));
    h.create_dir_all(&dir.join("src")).unwrap();
    h.write(&dir.join("notes.txt"), b"a needle here\r\nsecond line\r\n").unwrap();
    h.write(&dir.join("src/other.txt"), b"no match\r\n").unwrap();
    // (Opened as typed on Windows: C:\Users\...)
    let typed = turbine_host::win::win_path_of(&dir);
    let mut wb = Workbench::new(&[PathBuf::from(format!("ssh://{host}/{typed}"))]);
    wb.set_lsp_spawner(std::sync::Arc::new(|_, _| None));
    wb.driver_mut().cps = 0.0;
    wb.event(Event::Resize(120, 36));
    wait(&mut wb, "the connection", 60, |wb| {
        let t = screen(wb);
        t.contains(&format!("SSH: {host}")) && t.contains("notes.txt")
    });
    assert!(turbine_host::current().is_windows());
    // Opened, edited, saved: its CRLF lines kept.
    let f = dir.join("notes.txt");
    req(&mut wb, serde_json::json!({"cmd": "open", "path": f.display().to_string()}));
    wait(&mut wb, "the file", 30, |wb| screen(wb).contains("a needle here"));
    req(&mut wb, serde_json::json!({"cmd": "key", "key": "End"}));
    req(&mut wb, serde_json::json!({"cmd": "type", "text": " and more"}));
    req(&mut wb, serde_json::json!({"cmd": "key", "key": "Ctrl+S"}));
    wait(&mut wb, "the save", 30, |_| h.read(&f).is_ok_and(|t| t == b"a needle here and more\r\nsecond line\r\n"));
    // A terminal: PowerShell there, in the project.
    wb.run_command("terminal.new");
    std::thread::sleep(Duration::from_millis(500));
    wait(&mut wb, "the prompt", 30, |wb| screen(wb).contains("PS C:\\"));
    req(&mut wb, serde_json::json!({"cmd": "type", "text": "Write-Output (\"where-\" + $env:OS)"}));
    req(&mut wb, serde_json::json!({"cmd": "key", "key": "Enter"}));
    wait(&mut wb, "the terminal", 30, |wb| screen(wb).contains("where-Windows_NT"));
    assert!(screen(&mut wb).contains(&format!("PS {typed}>")) || screen(&mut wb).contains("turbine-wb-"), "{}", screen(&mut wb));
    // Searched (by ripgrep there, else through SFTP).
    wb.run_command("view.search");
    req(&mut wb, serde_json::json!({"cmd": "type", "text": "needle"}));
    req(&mut wb, serde_json::json!({"cmd": "key", "key": "Enter"}));
    wait(&mut wb, "the search", 60, |wb| screen(wb).contains("1 results in 1 files"));
    drop(wb);
    h.remove_dir_all(&dir).unwrap();
}
