//! Copying selected text. The interface captures the mouse to scroll the
//! conversation, which takes drag-selection away from the terminal, so the
//! interface selects and copies itself.

use std::io::Write;
use std::process::{Command, Stdio};

/// Puts `text` on the clipboard. Locally the platform's own tool is the most
/// reliable; over SSH only the terminal can reach the user's clipboard, via
/// OSC 52, which most current terminals accept.
pub fn copy(text: &str) -> Result<(), String> {
    let remote =
        std::env::var_os("SSH_TTY").is_some() || std::env::var_os("SSH_CONNECTION").is_some();
    if !remote && native(text) {
        return Ok(());
    }
    let mut stdout = std::io::stdout();
    write!(stdout, "\u{1b}]52;c;{}\u{7}", base64(text.as_bytes()))
        .and_then(|()| stdout.flush())
        .map_err(|error| format!("Could not copy: {error}"))
}

fn native(text: &str) -> bool {
    // `clip` reads the console code page and mangles non-ASCII text, so
    // PowerShell (told its input is UTF-8) goes first. WSL reaches the
    // Windows clipboard through `clip.exe` when no Linux tool is present.
    const POWERSHELL: &str = "[Console]::InputEncoding=[Text.Encoding]::UTF8; \
        Set-Clipboard -Value ([Console]::In.ReadToEnd())";
    let tools: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else if cfg!(windows) {
        &[
            (
                "powershell",
                &["-NoProfile", "-NonInteractive", "-Command", POWERSHELL],
            ),
            ("clip", &[]),
        ]
    } else {
        &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
            ("clip.exe", &[]),
        ]
    };
    tools.iter().any(|(program, args)| {
        let Ok(mut child) = Command::new(program)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        let written = child
            .stdin
            .take()
            .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
        child.wait().is_ok_and(|status| status.success()) && written
    })
}

/// Saves the image on the clipboard as a PNG in the temporary folder and
/// returns its path. `None` when the clipboard holds no image, or no tool here
/// can read one; over SSH the clipboard is the remote machine's, not the person's.
pub fn image() -> Option<std::path::PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or_default();
    let path = std::env::temp_dir().join(format!(
        "jackalope-paste-{}-{stamp}.png",
        std::process::id()
    ));
    let target = path.to_string_lossy().into_owned();
    let saved = if cfg!(windows) {
        const POWERSHELL: &str = "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
            $image = [Windows.Forms.Clipboard]::GetImage(); \
            if ($null -eq $image) { exit 1 }; \
            $image.Save($env:JACKALOPE_PASTE_PATH, [Drawing.Imaging.ImageFormat]::Png)";
        quiet(
            Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Sta",
                    "-Command",
                    POWERSHELL,
                ])
                .env("JACKALOPE_PASTE_PATH", &path),
        )
    } else if cfg!(target_os = "macos") {
        quiet(Command::new("pngpaste").arg(&path))
            || quiet(Command::new("osascript").args([
                "-e",
                "on run argv",
                "-e",
                "set target to open for access POSIX file (item 1 of argv) with write permission",
                "-e",
                "write (the clipboard as «class PNGf») to target",
                "-e",
                "close access target",
                "-e",
                "end run",
                target.as_str(),
            ]))
    } else {
        let tools: [(&str, &[&str]); 2] = [
            ("wl-paste", &["--type", "image/png"]),
            (
                "xclip",
                &["-selection", "clipboard", "-t", "image/png", "-o"],
            ),
        ];
        tools.iter().any(|(program, args)| {
            Command::new(program)
                .args(*args)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .is_ok_and(|output| {
                    output.status.success()
                        && !output.stdout.is_empty()
                        && std::fs::write(&path, &output.stdout).is_ok()
                })
        })
    };
    // A tool can exit cleanly having written nothing.
    let holds_image = std::fs::metadata(&path).is_ok_and(|metadata| metadata.len() > 0);
    if saved && holds_image {
        Some(path)
    } else {
        let _ = std::fs::remove_file(&path);
        None
    }
}

fn quiet(command: &mut Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let value = chunk.iter().enumerate().fold(0u32, |value, (index, byte)| {
            value | u32::from(*byte) << (16 - 8 * index)
        });
        for index in 0..4 {
            if index <= chunk.len() {
                out.push(ALPHABET[(value >> (18 - 6 * index) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard_alphabet_and_padding() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64("jackalope ⣿".as_bytes()), "amFja2Fsb3BlIOKjvw==");
    }
}
