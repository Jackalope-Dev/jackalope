/// Writes an executable into src-tauri/resources only when its bytes or mode differ.
/// `tauri dev` watches that directory and restarts the build on any change, including a
/// permission change, so rewriting an unchanged file restarts this script indefinitely.
fn stage(destination: &std::path::Path, bytes: &[u8]) {
    if std::fs::read(destination).ok().as_deref() != Some(bytes) {
        std::fs::write(destination, bytes).unwrap();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(destination).unwrap().permissions().mode();
        if mode & 0o777 != 0o755 {
            std::fs::set_permissions(destination, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
}

fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    // Tauri embeds `frontendDist` at compile time. Debug checks and tests of a
    // fresh worktree do not need the built frontend, so an empty one stands in;
    // release builds still require `pnpm build` (tauri build runs it).
    let frontend = root.join("../dist");
    if std::env::var("PROFILE").as_deref() == Ok("debug") && !frontend.exists() {
        std::fs::create_dir_all(&frontend).unwrap();
        println!("cargo:warning=apps/desktop/dist was missing; created it empty. Run pnpm build for a working window.");
    }
    let package = root.join("../../../node_modules/agent-browser");
    let metadata = std::fs::read_to_string(package.join("package.json"))
        .expect("Run pnpm install --frozen-lockfile before building Jackalope");
    assert!(
        metadata.contains("\"version\": \"0.45.1\""),
        "Unexpected agent-browser version"
    );
    let target = std::env::var("TARGET").unwrap();
    assert!(
        target.starts_with("aarch64") || target.starts_with("x86_64"),
        "Unsupported browser architecture: {target}"
    );
    let arm = target.starts_with("aarch64");
    // agent-browser ships each native binary in its own optional package.
    // Windows on ARM runs the x64 build.
    let binary = if target.contains("windows") {
        "win32-x64-msvc"
    } else if target.contains("apple") {
        if arm {
            "darwin-arm64"
        } else {
            "darwin-x64"
        }
    } else if target.contains("linux") {
        match (arm, target.contains("musl")) {
            (true, true) => "linux-arm64-musl",
            (true, false) => "linux-arm64-gnu",
            (false, true) => "linux-x64-musl",
            (false, false) => "linux-x64-gnu",
        }
    } else {
        panic!("agent-browser does not support target {target}")
    };
    let suffix = if target.contains("windows") {
        ".exe"
    } else {
        ""
    };
    let destination = root.join("resources/agent-browser");
    std::fs::create_dir_all(&destination).unwrap();
    // pnpm installs the platform package beside agent-browser's real directory;
    // a hoisting installer puts it in the top-level node_modules.
    let relative = format!("@agent-browser/cli-{binary}/bin/agent-browser{suffix}");
    let source = std::fs::canonicalize(&package)
        .ok()
        .and_then(|real| real.parent().map(|modules| modules.join(&relative)))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| root.join("../../../node_modules").join(&relative));
    println!("cargo:rerun-if-changed={}", source.display());
    println!(
        "cargo:rerun-if-changed={}",
        package.join("package.json").display()
    );
    let staged = destination.join(format!("agent-browser{suffix}"));
    let bytes = std::fs::read(&source).unwrap_or_else(|error| {
        panic!(
            "agent-browser's native binary is missing at {} ({error}). Run pnpm install --frozen-lockfile with optional dependencies enabled.",
            source.display()
        )
    });
    stage(&staged, &bytes);
    if target.contains("apple") {
        let source = root.join("src/commands/desktop_control/macos.swift");
        println!("cargo:rerun-if-changed={}", source.display());
        let header = root.join("src/commands/desktop_control/macos.h");
        let identity_source = root.join("src/commands/desktop_control/macos-process.c");
        println!("cargo:rerun-if-changed={}", header.display());
        println!("cargo:rerun-if-changed={}", identity_source.display());
        let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap())
            .join("jackalope-desktop-control");
        let swift_target = if target.starts_with("aarch64") {
            "arm64-apple-macos11.0"
        } else {
            "x86_64-apple-macos11.0"
        };
        let identity_object = output.with_extension("o");
        let status = std::process::Command::new("xcrun")
            .args([
                "clang",
                "-target",
                swift_target,
                "-O2",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-c",
            ])
            .arg(identity_source)
            .arg("-o")
            .arg(&identity_object)
            .status()
            .expect("macOS desktop control requires Xcode command-line tools");
        assert!(
            status.success(),
            "macOS process identity helper compilation failed"
        );
        let status = std::process::Command::new("xcrun")
            .args([
                "swiftc",
                "-swift-version",
                "5",
                "-O",
                "-target",
                swift_target,
            ])
            .arg(&source)
            .arg("-import-objc-header")
            .arg(header)
            .arg(identity_object)
            .arg("-o")
            .arg(&output)
            .status()
            .expect("Building macOS desktop control requires Xcode command-line tools");
        assert!(status.success(), "macOS desktop helper compilation failed");
        let destination = root.join("resources/desktop-control/jackalope-desktop-control");
        stage(&destination, &std::fs::read(&output).unwrap());
    }
    if target.contains("linux") {
        let source = root.join("src/commands/desktop_control/linux.c");
        println!(
            "cargo:rerun-if-changed={}",
            root.join("src/commands/desktop_control/linux-wayland.h")
                .display()
        );
        println!("cargo:rerun-if-changed={}", source.display());
        let mut compiler = cc::Build::new().get_compiler().to_command();
        compiler.args(["-std=c11", "-O2", "-Wall", "-Wextra", "-Werror"]);
        let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap())
            .join("jackalope-desktop-control");
        compiler.arg(&source).arg("-o").arg(&output);
        for package in [
            "gtk+-3.0",
            "atspi-2",
            "json-glib-1.0",
            "x11",
            "xi",
            "xtst",
            "xcomposite",
        ] {
            let library = pkg_config::Config::new()
                .cargo_metadata(false)
                .probe(package)
                .unwrap_or_else(|error| {
                    panic!("Install Linux desktop helper development library {package}: {error}")
                });
            for path in library.include_paths {
                compiler.arg("-I").arg(path);
            }
            for path in library.link_paths {
                compiler.arg("-L").arg(path);
            }
            for name in library.libs {
                compiler.arg(format!("-l{name}"));
            }
        }
        let status = compiler
            .status()
            .expect("Linux desktop control requires a native C compiler");
        assert!(status.success(), "Linux desktop helper compilation failed");
        let destination = root.join("resources/desktop-control/jackalope-desktop-control");
        stage(&destination, &std::fs::read(&output).unwrap());
    }
    let mut windows = tauri_build::WindowsAttributes::new();
    if target.ends_with("-windows-msvc") {
        // Tauri's manifest requests Common Controls v6, which the dialog and menu code
        // import TaskDialogIndirect from, but Tauri links it into the binaries only. A
        // library test that reaches that code then loads System32's comctl32 5.82, which
        // lacks it, and the test executable fails with STATUS_ENTRYPOINT_NOT_FOUND. The
        // linker embeds the same manifest in every executable instead.
        windows = tauri_build::WindowsAttributes::new_without_app_manifest();
        let manifest =
            std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("app.manifest");
        std::fs::write(&manifest, WINDOWS_APP_MANIFEST).unwrap();
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTUAC:NO");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    }
    if let Err(error) =
        tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
    {
        panic!("{error:#}");
    }
}

/// Tauri's default Windows application manifest.
const WINDOWS_APP_MANIFEST: &str = r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
</assembly>
"#;
