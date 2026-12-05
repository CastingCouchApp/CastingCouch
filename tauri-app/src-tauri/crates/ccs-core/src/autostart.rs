//! SYS7: start with the operating system (`General.StartWithWindows`).
//! Windows: HKCU Run key, macOS: LaunchAgent, Linux: XDG autostart entry.
use std::path::{Path, PathBuf};

pub const APP_ID: &str = "app.castingcouch";
pub const RUN_VALUE: &str = "CastingCouch";
pub const AUTOSTART_ARG: &str = "--autostart";
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn launch_agent_path(home: &Path) -> PathBuf {
    home.join("Library/LaunchAgents")
        .join(format!("{APP_ID}.plist"))
}

pub fn launch_agent(exe: &Path) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{APP_ID}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
        <string>{AUTOSTART_ARG}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#,
        xml_escape(&exe.display().to_string())
    )
}

pub fn desktop_entry_path(config: &Path) -> PathBuf {
    config.join("autostart").join("castingcouch.desktop")
}

pub fn desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=CastingCouch\nExec=\"{}\" {AUTOSTART_ARG}\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    )
}

/// `reg.exe` arguments for enabling (Some(exe)) or disabling (None) the Run value.
pub fn registry_args(exe: Option<&Path>) -> Vec<String> {
    match exe {
        Some(exe) => vec![
            "add".into(),
            RUN_KEY.into(),
            "/v".into(),
            RUN_VALUE.into(),
            "/t".into(),
            "REG_SZ".into(),
            "/d".into(),
            format!("\"{}\" {AUTOSTART_ARG}", exe.display()),
            "/f".into(),
        ],
        None => vec![
            "delete".into(),
            RUN_KEY.into(),
            "/v".into(),
            RUN_VALUE.into(),
            "/f".into(),
        ],
    }
}

fn write_or_remove(path: &Path, content: Option<String>) -> Result<(), String> {
    match content {
        Some(content) => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(path, content).map_err(|e| e.to_string())
        }
        None => match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        },
    }
}

/// File-based variants (macOS/Linux) with injectable roots for tests.
pub fn apply_file(path: &Path, content: Option<String>) -> Result<(), String> {
    write_or_remove(path, content)
        .map_err(|e| format!("Autostart konnte nicht geändert werden: {e}"))
}

/// Applies the setting for the current platform.
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if cfg!(target_os = "windows") {
        let status = std::process::Command::new("reg")
            .args(registry_args(enabled.then_some(exe.as_path())))
            .status()
            .map_err(|e| format!("Autostart konnte nicht geändert werden: {e}"))?;
        // Deleting a missing value fails; that already is the desired state.
        if status.success() || !enabled {
            Ok(())
        } else {
            Err(format!(
                "Autostart konnte nicht geändert werden (reg.exe {status})."
            ))
        }
    } else if cfg!(target_os = "macos") {
        let home = dirs::home_dir().ok_or("Benutzerordner nicht gefunden.")?;
        apply_file(
            &launch_agent_path(&home),
            enabled.then(|| launch_agent(&exe)),
        )
    } else {
        let config = dirs::config_dir().ok_or("Konfigurationsordner nicht gefunden.")?;
        apply_file(
            &desktop_entry_path(&config),
            enabled.then(|| desktop_entry(&exe)),
        )
    }
}

/// True when the app was launched by the OS autostart entry.
pub fn launched_by_autostart(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().any(|a| a == AUTOSTART_ARG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_point_to_the_executable_and_can_be_removed_again() {
        let dir = tempfile::tempdir().unwrap();
        let exe = Path::new("/Applications/Casting & Couch.app/Contents/MacOS/castingcouch");
        let plist = launch_agent_path(dir.path());
        apply_file(&plist, Some(launch_agent(exe))).unwrap();
        let text = std::fs::read_to_string(&plist).unwrap();
        assert!(text.contains(
            "<string>/Applications/Casting &amp; Couch.app/Contents/MacOS/castingcouch</string>"
        ));
        assert!(text.contains("<key>RunAtLoad</key>"));
        assert!(text.contains(AUTOSTART_ARG));
        apply_file(&plist, None).unwrap();
        assert!(!plist.exists());
        apply_file(&plist, None).unwrap();
        let desktop = desktop_entry_path(dir.path());
        apply_file(&desktop, Some(desktop_entry(exe))).unwrap();
        assert!(std::fs::read_to_string(desktop)
            .unwrap()
            .contains("Exec=\"/Applications/Casting & Couch.app"));
        let add = registry_args(Some(Path::new(r"C:\Apps\CastingCouch\castingcouch.exe")));
        assert_eq!(add[0], "add");
        assert_eq!(
            add[7],
            r#""C:\Apps\CastingCouch\castingcouch.exe" --autostart"#
        );
        assert_eq!(registry_args(None)[0], "delete");
        assert!(launched_by_autostart(["app".into(), "--autostart".into()]));
        assert!(!launched_by_autostart(["app".into()]));
    }
}
