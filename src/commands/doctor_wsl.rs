//! WSL browser routing for `demo doctor` (split from `doctor.rs`).

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::{Error, Result};

/// WSL browser routing: after installing Chrome on WSL, the desktop defaults
/// get hijacked. Report the measured state and offer to route human-facing
/// links to the Windows browser instead.
pub(super) fn handle_wsl_browser_routing() -> Result<()> {
    let env = WslBrowserEnv::from_home_or_temp();
    let state = WslBrowserState::detect();
    wsl_browser_routing_inner(
        &env,
        &state,
        std::io::stdin().is_terminal(),
        ask_route_prompt,
        register_desktop_default,
    )
}

/// Register a .desktop entry as the default for http/https/html schemes.
/// Injectable so tests can record calls without mutating the real desktop.
pub(super) fn register_desktop_default(desktop_name: &str) -> Result<bool> {
    let mime_script = format!(
        "xdg-mime default {desktop_name} x-scheme-handler/http \
         x-scheme-handler/https text/html"
    );
    let (_, mime_ok) = run_silent(&mime_script)?;
    let settings_script = format!("xdg-settings set default-web-browser {desktop_name}");
    let (_, settings_ok) = run_silent(&settings_script)?;
    Ok(mime_ok && settings_ok)
}

/// The measured state of desktop browser defaults on WSL.
pub(super) struct WslBrowserState {
    pub(super) default_web_browser: String,
    pub(super) scheme_handler_https: String,
}

impl WslBrowserState {
    pub(super) fn detect() -> Self {
        let default_web_browser = run_silent("xdg-settings get default-web-browser")
            .map(|(s, _)| s)
            .unwrap_or_else(|_| "(unknown)".to_string());
        let scheme_handler_https = run_silent("xdg-mime query default x-scheme-handler/https")
            .map(|(s, _)| s)
            .unwrap_or_else(|_| "(unknown)".to_string());
        Self {
            default_web_browser,
            scheme_handler_https,
        }
    }

    pub(super) fn points_at_chrome(&self) -> bool {
        let d = &self.default_web_browser;
        let s = &self.scheme_handler_https;
        d.contains("google-chrome") || s.contains("google-chrome")
    }
}

/// Paths and directories used by the WSL browser routing. Separated so tests
/// can point at a tempdir without touching the real home.
pub(super) struct WslBrowserEnv {
    pub(super) home: PathBuf,
    pub(super) xdg_data_home: PathBuf,
    pub(super) shell_profile: PathBuf,
}

impl WslBrowserEnv {
    pub(super) fn from_home_or_temp() -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        let xdg_data_home = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share"));
        let shell_profile = home.join(".bashrc");
        Self {
            home,
            xdg_data_home,
            shell_profile,
        }
    }

    pub(super) fn launcher_path(&self) -> PathBuf {
        self.home.join(".local/bin/wsl-open-browser")
    }

    pub(super) fn desktop_path(&self) -> PathBuf {
        self.xdg_data_home
            .join("applications/wsl-open-browser.desktop")
    }
}

/// Inner routing logic, parameterised by detected browser state, TTY-ness, a
/// prompt closure, and a registration closure so tests can exercise both paths
/// without a real terminal or touching the developer's real desktop config.
pub(super) fn wsl_browser_routing_inner(
    env: &WslBrowserEnv,
    state: &WslBrowserState,
    is_tty: bool,
    prompt: impl FnOnce() -> bool,
    register_default: impl FnOnce(&str) -> Result<bool>,
) -> Result<()> {
    println!("\n→ WSL browser routing:");
    println!(
        "    xdg-settings get default-web-browser = {}",
        state.default_web_browser.trim()
    );
    println!(
        "    xdg-mime query default x-scheme-handler/https = {}",
        state.scheme_handler_https.trim()
    );

    if !state.points_at_chrome() {
        println!("    (default does not point at the installed Chrome — no routing needed)");
        return Ok(());
    }

    println!(
        "\n    The installed Chrome just registered itself as the default for http/https.\n\
         That means `gh auth login`, `xdg-open`, and anything reading the desktop\n\
         database will open links in a browser that has no profile and no mouse\n\
         under WSL. An OAuth flow that opens there is a dead end."
    );

    let do_route = if !is_tty {
        println!(
            "\n    (non-interactive: not prompting — run `demo doctor --route-browser` to fix)"
        );
        print_routing_commands(env);
        return Ok(());
    } else {
        prompt()
    };

    if do_route {
        apply_wsl_browser_routing(env, state, register_default)?;
    } else {
        println!("\n    Left desktop defaults unchanged. To route later:");
        print_routing_commands(env);
    }

    Ok(())
}

/// Ask the user whether to route human-facing links to the Windows browser.
/// Default is yes.
pub(super) fn ask_route_prompt() -> bool {
    inquire::Confirm::new("Route human-facing links (http/https) to the Windows browser?")
        .with_default(true)
        .prompt()
        .unwrap_or_default()
}

/// Write the launcher, .desktop entry, and BROWSER export. Idempotent.
pub(super) fn apply_wsl_browser_routing(
    env: &WslBrowserEnv,
    state: &WslBrowserState,
    register_default: impl FnOnce(&str) -> Result<bool>,
) -> Result<()> {
    let launcher = env.launcher_path();
    let desktop = env.desktop_path();
    let profile = &env.shell_profile;

    // Write launcher script.
    if let Some(parent) = launcher.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| Error::Export(format!("creating {}: {e}", parent.display())))?;
    }
    std::fs::write(&launcher, launcher_script())
        .map_err(|e| Error::Export(format!("writing {}: {e}", launcher.display())))?;
    make_executable(&launcher)?;

    // Write .desktop entry with absolute Exec path.
    if let Some(parent) = desktop.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| Error::Export(format!("creating {}: {e}", parent.display())))?;
    }
    std::fs::write(&desktop, desktop_entry(&launcher))
        .map_err(|e| Error::Export(format!("writing {}: {e}", desktop.display())))?;

    // Register as default for http/https/html (injectable for tests).
    let desktop_name = "wsl-open-browser.desktop";
    let all_ok = register_default(desktop_name)?;

    // Add BROWSER export to shell profile (idempotent).
    let browser_line = format!("export BROWSER={}", launcher.display());
    append_line_idempotent(profile, &browser_line)?;

    println!("\n    Wrote:");
    println!("      {}", launcher.display());
    println!("      {}", desktop.display());
    println!("      {} (appended: {})", profile.display(), browser_line);
    if !all_ok {
        println!(
            "\n    Warning: xdg-mime/xdg-settings registration failed \
             (xdg-utils may not be installed). The .desktop file is written \
             but may not be the default handler."
        );
    }
    println!("\n    To undo:");
    print_undo_commands(env, state);

    Ok(())
}

/// The launcher script content. Uses PowerShell's Start-Process to pass the URL
/// as a single argument (cmd.exe /c start splits on &).
pub(super) fn launcher_script() -> String {
    r#"#!/bin/sh
# Route a URL to the Windows-side default browser via PowerShell.
# Uses Start-Process so the URL is passed as a single argument — cmd.exe /c start
# splits on & and breaks OAuth callbacks.
exec powershell.exe -NoProfile -Command "Start-Process \"$1\""
"#
    .to_string()
}

/// The .desktop entry content. Uses the absolute launcher path in Exec so the
/// desktop-handler path works even if ~/.local/bin is not on $PATH.
pub(super) fn desktop_entry(launcher_path: &Path) -> String {
    format!(
        r#"[Desktop Entry]
Version=1.0
Type=Application
Name=WSL Open Browser
Comment=Open URLs in the Windows-side default browser
Exec={} %u
Terminal=false
Categories=Network;WebBrowser;
MimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;
"#,
        launcher_path.display()
    )
}

/// Make a file executable (chmod +x).
///
/// Unix only: the whole browser-routing feature is (it detects WSL by reading
/// `/proc/version` and registers a `.desktop` handler), but this helper was the
/// one piece that failed to *compile* elsewhere — `std::os::unix` does not exist
/// on Windows, and the release build only found out on the Windows runner, after
/// the tag had already been cut.
#[cfg(unix)]
pub(super) fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(path)
        .map_err(|e| Error::Export(format!("metadata {}: {e}", path.display())))?
        .permissions();
    let mode = perms.mode() | 0o111;
    perms.set_mode(mode);
    std::fs::set_permissions(path, perms)
        .map_err(|e| Error::Export(format!("chmod {}: {e}", path.display())))?;
    Ok(())
}

/// On Windows there is no execute bit to set, so this is a no-op that keeps the
/// callers compiling. The feature itself never runs there — `is_wsl()` is false.
#[cfg(not(unix))]
pub(super) fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

/// Append a line to a file if it is not already present. Idempotent.
pub(super) fn append_line_idempotent(path: &Path, line: &str) -> Result<()> {
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    if existing.lines().any(|l| l.trim() == line.trim()) {
        return Ok(());
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| Error::Export(format!("opening {}: {e}", path.display())))?;
    writeln!(f, "{}", line)
        .map_err(|e| Error::Export(format!("writing {}: {e}", path.display())))?;
    Ok(())
}

/// Print the commands to route browser links to Windows.
pub(super) fn print_routing_commands(env: &WslBrowserEnv) {
    println!("\n    To route manually:");
    println!(
        "      mkdir -p {}",
        env.launcher_path().parent().unwrap().display()
    );
    println!("      cat > {} <<'EOF'", env.launcher_path().display());
    println!("{}", launcher_script());
    println!("EOF");
    println!("      chmod +x {}", env.launcher_path().display());
    println!(
        "      mkdir -p {}",
        env.desktop_path().parent().unwrap().display()
    );
    println!("      cat > {} <<'EOF'", env.desktop_path().display());
    println!("{}", desktop_entry(&env.launcher_path()));
    println!("EOF");
    println!(
        "      xdg-mime default wsl-open-browser.desktop x-scheme-handler/http \
         x-scheme-handler/https text/html"
    );
    println!("      xdg-settings set default-web-browser wsl-open-browser.desktop");
    println!(
        "      echo 'export BROWSER={}' >> {}",
        env.launcher_path().display(),
        env.shell_profile.display()
    );
}

/// Print the commands to undo the routing. Uses the measured default browser
/// from state rather than a hard-coded name, so the undo restores what was
/// there before (e.g. google-chrome-stable.desktop).
pub(super) fn print_undo_commands(env: &WslBrowserEnv, state: &WslBrowserState) {
    let previous = state.default_web_browser.trim();
    println!("      rm {}", env.launcher_path().display());
    println!("      rm {}", env.desktop_path().display());
    println!(
        "      xdg-mime default {previous} x-scheme-handler/http \
         x-scheme-handler/https text/html"
    );
    println!("      xdg-settings set default-web-browser {previous}");
    println!(
        "      sed -i '\\|export BROWSER={}|d' {}",
        env.launcher_path().display(),
        env.shell_profile.display()
    );
}

/// Run a command and capture its stdout (trimmed) plus whether it exited successfully.
pub(super) fn run_silent(script: &str) -> Result<(String, bool)> {
    let output = Command::new("bash")
        .arg("-c")
        .arg(script)
        .output()
        .map_err(|e| Error::Export(format!("running `{script}`: {e}")))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok((stdout, output.status.success()))
}
