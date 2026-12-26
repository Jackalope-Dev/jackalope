//! Running the computer agent on a Linux machine a provider creates.
//!
//! [`script`] is one root setup script for a Debian or Ubuntu machine. It
//! keeps the pairing secret and viewer password in a root-only environment
//! file, then starts the agent one of two ways:
//!
//! - With Docker on the machine and `JACKALOPE_COMPUTER_IMAGE` set, it runs
//!   that published image with the agent and viewer ports bound to loopback.
//! - Otherwise (no Docker, or the image cannot be pulled, as for a build that
//!   was never published) it installs what the image holds: the Dockerfile's
//!   packages and npm tools, this version's `agent.py`, `protocol.json` and
//!   `start.sh` in `/opt/jackalope`, and the `bot` user, and leaves
//!   `/opt/jackalope/run.sh`, which runs `start.sh` as `bot` with the image's
//!   environment. It starts that in the background unless
//!   `JACKALOPE_COMPUTER_SERVICE=1` says the provider's own service manager
//!   will run it.
//!
//! Ubuntu has no Chromium package, only a stub that installs the snap and
//! needs snapd, which machines without systemd cannot run. Where the
//! `chromium` package is missing or such a stub, the script installs Google
//! Chrome from Google's signed repository instead (x86-64 only) and links it
//! as `chromium`; elsewhere the computer has no browser.
//!
//! The packages, npm tools and environment are read from the bundled
//! Dockerfile when the script is made, so the image stays their only source.
//! The script holds no secret: its caller sets `JACKALOPE_COMPUTER_TOKEN` and
//! `JACKALOPE_VNC_PASSWORD`, and `JACKALOPE_AGENT_HOST` when the provider's
//! route reaches the agent on another address than loopback.

use base64::Engine;
use std::path::Path;

/// Holds `JACKALOPE_COMPUTER_TOKEN` and `JACKALOPE_VNC_PASSWORD`, mode 0600.
pub(crate) const ENV_FILE: &str = "/etc/jackalope/computer.env";
/// Runs `start.sh` as `bot` in the foreground, for a service manager.
pub(crate) const RUN_SCRIPT: &str = "/opt/jackalope/run.sh";
pub(crate) const CONTAINER: &str = "jackalope-computer";
/// The agent and viewer ports of `start.sh`.
pub(crate) const AGENT_PORT: u16 = 8765;
pub(crate) const VIEWER_PORT: u16 = 6080;

const MISSING: &str = "The bot computer image definition is incomplete. Reinstall Jackalope.";

/// A Dockerfile's instructions, each with its continued lines joined.
fn instructions(dockerfile: &str) -> Vec<String> {
    let mut joined = Vec::new();
    let mut current = String::new();
    for line in dockerfile.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        match line.strip_suffix('\\') {
            Some(part) => {
                current.push_str(part);
                current.push(' ');
            }
            None => {
                current.push_str(line);
                if !current.trim().is_empty() {
                    joined.push(std::mem::take(&mut current));
                }
                current.clear();
            }
        }
    }
    joined
}

/// The arguments after `command` up to the next `&&`, without options.
fn arguments<'a>(instruction: &'a str, command: &str) -> Vec<&'a str> {
    let Some(start) = instruction.find(command) else {
        return Vec::new();
    };
    instruction[start + command.len()..]
        .split("&&")
        .next()
        .unwrap_or("")
        .split_whitespace()
        .filter(|word| !word.starts_with('-'))
        .collect()
}

/// The Debian packages the image installs.
pub(crate) fn packages(dockerfile: &str) -> Vec<String> {
    instructions(dockerfile)
        .iter()
        .flat_map(|instruction| arguments(instruction, "apt-get install"))
        .map(str::to_owned)
        .collect()
}

/// The npm packages the image installs globally, with their pinned versions.
pub(crate) fn npm_packages(dockerfile: &str) -> Vec<String> {
    instructions(dockerfile)
        .iter()
        .flat_map(|instruction| arguments(instruction, "npm install"))
        .map(str::to_owned)
        .collect()
}

/// The image's `ENV` assignments, as written.
pub(crate) fn environment(dockerfile: &str) -> Vec<String> {
    instructions(dockerfile)
        .iter()
        .filter_map(|instruction| instruction.strip_prefix("ENV "))
        .flat_map(str::split_whitespace)
        .filter(|assignment| assignment.contains('='))
        .map(str::to_owned)
        .collect()
}

fn embedded(directory: &Path, name: &str) -> Result<String, String> {
    let bytes = std::fs::read(directory.join(name)).map_err(|_| MISSING.to_string())?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(encoded
        .as_bytes()
        .chunks(76)
        .map(|line| String::from_utf8_lossy(line).into_owned())
        .collect::<Vec<_>>()
        .join("\n"))
}

/// The `docker run` command for the published image on a provider's machine:
/// restarted with the machine, ports on loopback only, secrets from [`ENV_FILE`].
pub(crate) fn container_command(image: &str) -> String {
    format!(
        "docker run -d --name {CONTAINER} --restart unless-stopped --init --shm-size 1g \
         -p 127.0.0.1:{AGENT_PORT}:{AGENT_PORT} -p 127.0.0.1:{VIEWER_PORT}:{VIEWER_PORT} \
         --env-file {ENV_FILE} {image}"
    )
}

/// The setup script for this app version's agent in `directory`.
pub(crate) fn script(directory: &Path, version: &str) -> Result<String, String> {
    let dockerfile =
        std::fs::read_to_string(directory.join("Dockerfile")).map_err(|_| MISSING.to_string())?;
    let packages = packages(&dockerfile).join(" ");
    let npm = npm_packages(&dockerfile).join(" ");
    let exports = environment(&dockerfile)
        .iter()
        .map(|assignment| format!("export {assignment}"))
        .collect::<Vec<_>>()
        .join("\n");
    if packages.is_empty() || npm.is_empty() || exports.is_empty() {
        return Err(MISSING.into());
    }
    let agent = embedded(directory, "agent.py")?;
    let protocol = embedded(directory, "protocol.json")?;
    let start = embedded(directory, "start.sh")?;
    let container = container_command("\"$image\"");
    Ok(format!(
        r#"#!/bin/sh
# Sets up this Linux machine as a Jackalope computer (Jackalope {version}).
# Run as root on Debian or Ubuntu with JACKALOPE_COMPUTER_TOKEN set, and
# JACKALOPE_VNC_PASSWORD for a viewer. With Docker and JACKALOPE_COMPUTER_IMAGE
# it runs that image; otherwise it installs the agent in /opt/jackalope.
# Run it again to update the agent or change the secrets.
set -eu
if [ "$(id -u)" != 0 ]; then
  echo "Run this as root." >&2
  exit 1
fi
pairing="${{JACKALOPE_COMPUTER_TOKEN:-}}"
if [ "${{#pairing}}" -lt 32 ]; then
  echo "Set JACKALOPE_COMPUTER_TOKEN to the computer's pairing secret (32 or more characters)." >&2
  exit 1
fi
mkdir -p /etc/jackalope /opt/jackalope
(umask 077 && printf 'JACKALOPE_COMPUTER_TOKEN=%s\nJACKALOPE_VNC_PASSWORD=%s\n' "$pairing" "${{JACKALOPE_VNC_PASSWORD:-}}" > {ENV_FILE})
if [ -n "${{JACKALOPE_AGENT_HOST:-}}" ]; then
  printf 'JACKALOPE_AGENT_HOST=%s\n' "$JACKALOPE_AGENT_HOST" >> {ENV_FILE}
fi

image="${{JACKALOPE_COMPUTER_IMAGE:-}}"
if [ -n "$image" ] && command -v docker >/dev/null 2>&1 && docker pull "$image"; then
  docker rm -f {CONTAINER} >/dev/null 2>&1 || true
  {container}
  echo "The Jackalope computer runs in Docker as {CONTAINER}."
  exit 0
fi

export DEBIAN_FRONTEND=noninteractive
packages="{packages}"
apt-get update
browser=chromium
if ! apt-cache show chromium 2>/dev/null | grep -q '^Version:' \
  || apt-cache show chromium 2>/dev/null | grep -q '^Pre-Depends:.*snapd'; then
  packages=$(printf ' %s ' "$packages" | sed 's/ chromium / /')
  browser=chrome
fi
apt-get install -y --no-install-recommends $packages
if [ "$browser" = chrome ]; then
  if [ "$(dpkg --print-architecture)" = amd64 ]; then
    apt-get install -y --no-install-recommends curl
    install -d -m 0755 /etc/apt/keyrings
    curl -fsSL https://dl.google.com/linux/linux_signing_key.pub -o /etc/apt/keyrings/google-chrome.asc
    echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/google-chrome.asc] https://dl.google.com/linux/chrome/deb/ stable main" \
      > /etc/apt/sources.list.d/google-chrome.list
    apt-get update
    apt-get install -y --no-install-recommends google-chrome-stable
    ln -sf /usr/bin/google-chrome-stable /usr/local/bin/chromium
  else
    echo "This system has no Chromium package, so the computer has no browser." >&2
  fi
fi
id bot >/dev/null 2>&1 || useradd --create-home --shell /bin/bash bot
npm install --global --no-fund --no-audit {npm}
chmod 0755 /usr/local/lib/node_modules/agent-browser/node_modules/@agent-browser/cli-linux-*/bin/agent-browser \
  /usr/local/lib/node_modules/agent-browser/bin/agent-browser-linux-* 2>/dev/null || true
decode() {{ base64 -d > "$1.tmp" && mv "$1.tmp" "$1"; }}
decode /opt/jackalope/agent.py <<'JACKALOPE_AGENT'
{agent}
JACKALOPE_AGENT
decode /opt/jackalope/protocol.json <<'JACKALOPE_PROTOCOL'
{protocol}
JACKALOPE_PROTOCOL
decode /opt/jackalope/start.sh <<'JACKALOPE_START'
{start}
JACKALOPE_START
chmod 0755 /opt/jackalope/start.sh
chmod 0644 /opt/jackalope/agent.py /opt/jackalope/protocol.json
cat > {RUN_SCRIPT} <<'JACKALOPE_RUN'
#!/bin/sh
# Runs the Jackalope computer as the bot user with the image's environment.
set -eu
set -a
. {ENV_FILE}
set +a
export HOME=/home/bot
{exports}
# Providers reach the agent through their own route or forward to loopback;
# the machine may have a public address with inbound traffic open.
export JACKALOPE_AGENT_HOST="${{JACKALOPE_AGENT_HOST:-127.0.0.1}}"
# A service manager restarting this may leave the previous start's agent and
# display running, holding their port and display.
pkill -u bot -f '/opt/jackalope/agent.py http' 2>/dev/null || true
pkill -u bot -x Xvfb 2>/dev/null || true
cd /home/bot
exec runuser -u bot --preserve-environment -- /opt/jackalope/start.sh
JACKALOPE_RUN
chmod 0700 {RUN_SCRIPT}
if [ "${{JACKALOPE_COMPUTER_SERVICE:-}}" = 1 ]; then
  echo "The Jackalope computer is installed. Run {RUN_SCRIPT} as a service."
  exit 0
fi
pkill -u bot -f /opt/jackalope/start.sh 2>/dev/null || true
nohup {RUN_SCRIPT} >/var/log/jackalope-computer.log 2>&1 &
echo "The Jackalope computer agent is starting on port {AGENT_PORT}. See /var/log/jackalope-computer.log."
"#
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn bundled() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/computer")
    }

    fn dockerfile() -> String {
        std::fs::read_to_string(bundled().join("Dockerfile")).unwrap()
    }

    #[test]
    fn the_script_installs_exactly_what_the_image_does() {
        let dockerfile = dockerfile();
        let packages = packages(&dockerfile);
        for expected in [
            "xvfb",
            "openbox",
            "x11vnc",
            "novnc",
            "websockify",
            "chromium",
            "python3",
            "python3-pyatspi",
            "xdotool",
            "socat",
            "git",
            "nodejs",
            "npm",
        ] {
            assert!(packages.iter().any(|p| p == expected), "{expected}");
        }
        assert!(packages.iter().all(|p| p
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-.+".contains(c))));
        let npm = npm_packages(&dockerfile);
        assert!(npm.iter().any(|p| p == "@openai/codex"));
        assert!(npm.iter().any(|p| p.starts_with("agent-browser@")));
        assert_eq!(npm.len(), 2);
        let environment = environment(&dockerfile);
        for key in [
            "PATH=",
            "DISPLAY=",
            "DBUS_SESSION_BUS_ADDRESS=",
            "XDG_RUNTIME_DIR=",
            "LANG=",
        ] {
            assert!(environment.iter().any(|e| e.starts_with(key)), "{key}");
        }

        let text = script(&bundled(), "9.9.9").unwrap();
        let install = text
            .lines()
            .find_map(|line| line.strip_prefix("packages=\""))
            .unwrap();
        let installed: Vec<&str> = install.trim_end_matches('"').split_whitespace().collect();
        assert_eq!(installed, packages);
        assert!(text.contains("apt-get install -y --no-install-recommends $packages"));
        assert!(text.contains(&format!(
            "npm install --global --no-fund --no-audit {}",
            npm.join(" ")
        )));
        for assignment in &environment {
            assert!(
                text.contains(&format!("export {assignment}")),
                "{assignment}"
            );
        }
    }

    #[test]
    fn the_script_carries_this_versions_agent_and_no_secret() {
        let text = script(&bundled(), "9.9.9").unwrap();
        assert!(text.starts_with("#!/bin/sh\n"));
        assert!(text.contains("Jackalope 9.9.9"));
        let section = |marker: &str| {
            let start = text.find(&format!("<<'{marker}'\n")).unwrap() + marker.len() + 4;
            let end = start + text[start..].find(&format!("\n{marker}\n")).unwrap();
            base64::engine::general_purpose::STANDARD
                .decode(text[start..end].replace('\n', ""))
                .unwrap()
        };
        for (marker, file) in [
            ("JACKALOPE_AGENT", "agent.py"),
            ("JACKALOPE_PROTOCOL", "protocol.json"),
            ("JACKALOPE_START", "start.sh"),
        ] {
            assert_eq!(
                section(marker),
                std::fs::read(bundled().join(file)).unwrap()
            );
        }
        // Secrets come from the caller's environment into a root-only file.
        assert!(text.contains("pairing=\"${JACKALOPE_COMPUTER_TOKEN:-}\""));
        assert!(text.contains("(umask 077 && printf"));
        assert!(text.contains(&format!("> {ENV_FILE})")));
        assert!(text.contains("exec runuser -u bot"));
        // Outside Docker the agent listens on loopback only.
        assert!(
            text.contains(r#"export JACKALOPE_AGENT_HOST="${JACKALOPE_AGENT_HOST:-127.0.0.1}""#)
        );
        assert!(script(Path::new("/nonexistent"), "1").is_err());
    }

    #[test]
    fn the_image_runs_with_loopback_ports_and_the_secret_file() {
        assert_eq!(
            container_command("ghcr.io/x/y:1-abc"),
            "docker run -d --name jackalope-computer --restart unless-stopped --init --shm-size 1g \
             -p 127.0.0.1:8765:8765 -p 127.0.0.1:6080:6080 \
             --env-file /etc/jackalope/computer.env ghcr.io/x/y:1-abc"
        );
        let text = script(&bundled(), "9.9.9").unwrap();
        assert!(text.contains(&container_command("\"$image\"")));
        // The image is tried first and the install is the fallback.
        assert!(text.find("docker pull").unwrap() < text.find("apt-get install").unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn the_script_and_its_launcher_are_valid_shell() {
        let folder = std::env::temp_dir().join(format!("jackalope-linux-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        let text = script(&bundled(), "9.9.9").unwrap();
        let path = folder.join("setup.sh");
        std::fs::write(&path, &text).unwrap();
        let start = text.find("<<'JACKALOPE_RUN'\n").unwrap() + "<<'JACKALOPE_RUN'\n".len();
        let end = start + text[start..].find("\nJACKALOPE_RUN\n").unwrap();
        let launcher = folder.join("run.sh");
        std::fs::write(&launcher, &text[start..end]).unwrap();
        for file in [&path, &launcher] {
            let checked = std::process::Command::new("/bin/sh")
                .arg("-n")
                .arg(file)
                .output()
                .unwrap();
            assert!(
                checked.status.success(),
                "{}",
                String::from_utf8_lossy(&checked.stderr)
            );
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
