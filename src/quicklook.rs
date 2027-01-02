//! macOS Quick Look extension installer, status checker, uninstaller, and theme sync.
//!
//! Uses only macOS base OS tools (`/usr/bin/curl`, `shasum`, `ditto`, `codesign`,
//! `plutil`, `pluginkit`, `qlmanage`, and `lsregister`) so no extra Rust crates
//! and no Xcode/Command Line Tools are required on end-user Macs.

use std::path::Path;

use anyhow::Result;

use crate::cli::Cli;

pub const APP_NAME: &str = "mhtml Quick Look.app";
pub const EXT_NAME: &str = "mhtml Quick Look Preview.appex";
pub const HOST_BUNDLE_ID: &str = "com.doggy8088.mhtml.quicklook";
pub const EXT_BUNDLE_ID: &str = "com.doggy8088.mhtml.quicklook.preview";
pub const EXPECTED_TEAM_ID: &str = "XKF69LC6US";
pub const EXPECTED_AUTHORITY: &str = "Developer ID Application: Duotify Inc. (XKF69LC6US)";
pub const RELEASE_BASE_URL: &str = "https://github.com/doggy8088/mhtml/releases/download";

#[cfg(target_os = "macos")]
mod macos {
    use std::env;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use anyhow::{Context, Result, bail};

    use super::{
        APP_NAME, EXPECTED_AUTHORITY, EXPECTED_TEAM_ID, EXT_BUNDLE_ID, EXT_NAME, HOST_BUNDLE_ID,
        RELEASE_BASE_URL, asset_name_for_arch, parse_codesign_info, parse_pluginkit_status,
        parse_sha256_file, resolve_builtin_theme, serialize_settings_json,
    };
    use crate::cli::Cli;
    use crate::config;

    const CURL: &str = "/usr/bin/curl";
    const SHASUM: &str = "/usr/bin/shasum";
    const DITTO: &str = "/usr/bin/ditto";
    const CODESIGN: &str = "/usr/bin/codesign";
    const PLUTIL: &str = "/usr/bin/plutil";
    const PLUGINKIT: &str = "/usr/bin/pluginkit";
    const QLMANAGE: &str = "/usr/bin/qlmanage";
    const LSREGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

    const SYSTEM_SETTINGS_GUIDE: &str = "Enable manually in: System Settings → General → Login Items & Extensions → Quick Look → mhtml Quick Look\n\
         （系統設定 → 一般 → 登入項目與延伸功能 → 快速查看 → mhtml Quick Look）";

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(prefix: &str) -> Result<Self> {
            let pid = std::process::id();
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let path = env::temp_dir().join(format!("{prefix}-{pid}-{nanos}"));
            fs::create_dir_all(&path)
                .with_context(|| format!("failed to create temp directory {}", path.display()))?;
            Ok(Self(path))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn tool_path(env_key: &str, default: &'static str) -> String {
        env::var(env_key)
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default.to_string())
    }

    fn pluginkit_bin() -> String {
        tool_path("MHTML_QUICKLOOK_PLUGINKIT", PLUGINKIT)
    }

    fn lsregister_bin() -> String {
        tool_path("MHTML_QUICKLOOK_LSREGISTER", LSREGISTER)
    }

    fn qlmanage_bin() -> String {
        tool_path("MHTML_QUICKLOOK_QLMANAGE", QLMANAGE)
    }

    fn install_dir() -> Result<PathBuf> {
        if let Some(custom) = env::var_os("MHTML_QUICKLOOK_INSTALL_DIR").filter(|v| !v.is_empty()) {
            return Ok(PathBuf::from(custom));
        }
        let home = dirs::home_dir()
            .context("could not determine the home directory for ~/Applications")?;
        Ok(home.join("Applications"))
    }

    fn app_path() -> Result<PathBuf> {
        Ok(install_dir()?.join(APP_NAME))
    }

    fn appex_path(app: &Path) -> PathBuf {
        app.join("Contents").join("PlugIns").join(EXT_NAME)
    }

    fn settings_path() -> Result<PathBuf> {
        if let Some(custom) = env::var_os("MHTML_QUICKLOOK_SETTINGS_PATH").filter(|v| !v.is_empty())
        {
            return Ok(PathBuf::from(custom));
        }
        let home = dirs::home_dir().context("could not determine the home directory")?;
        Ok(home
            .join("Library")
            .join("Containers")
            .join(EXT_BUNDLE_ID)
            .join("Data")
            .join("Library")
            .join("Application Support")
            .join("mhtml-quicklook")
            .join("settings.json"))
    }

    fn download_base_url() -> String {
        if let Some(custom) = env::var("MHTML_DOWNLOAD_BASE")
            .ok()
            .filter(|s| !s.is_empty())
        {
            return custom.trim_end_matches('/').to_string();
        }
        format!("{RELEASE_BASE_URL}/v{}", env!("CARGO_PKG_VERSION"))
    }

    fn allow_dev_signing(from: Option<&Path>) -> bool {
        if from.is_none() {
            return false;
        }
        matches!(
            env::var("MHTML_QUICKLOOK_ALLOW_DEV_SIGNING")
                .ok()
                .as_deref(),
            Some("1") | Some("true") | Some("yes")
        )
    }

    fn run_capture(program: &str, args: &[&str]) -> Result<std::process::Output> {
        Command::new(program)
            .args(args)
            .output()
            .with_context(|| format!("failed to run {program}"))
    }

    fn run_checked(program: &str, args: &[&str], label: &str) -> Result<std::process::Output> {
        let output = run_capture(program, args)?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let detail = if !stderr.trim().is_empty() {
                stderr.trim().to_string()
            } else {
                stdout.trim().to_string()
            };
            bail!("{label} failed ({program}): {detail}");
        }
        Ok(output)
    }

    fn read_plist_value(plist: &Path, key_path: &str) -> Result<String> {
        let plist_str = plist
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", plist.display()))?;
        let output = run_checked(
            PLUTIL,
            &["-extract", key_path, "raw", "-o", "-", plist_str],
            &format!("reading {key_path} from {}", plist.display()),
        )?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    struct BundleInfo {
        bundle_id: String,
        version: String,
    }

    fn read_bundle_info(bundle: &Path) -> Result<BundleInfo> {
        let plist = bundle.join("Contents").join("Info.plist");
        if !plist.is_file() {
            bail!("missing Info.plist at {}", plist.display());
        }
        let bundle_id = read_plist_value(&plist, "CFBundleIdentifier")?;
        let version = read_plist_value(&plist, "CFBundleShortVersionString")?;
        Ok(BundleInfo { bundle_id, version })
    }

    fn verify_owned_app(app: &Path) -> Result<BundleInfo> {
        let info = read_bundle_info(app)?;
        if info.bundle_id != HOST_BUNDLE_ID {
            bail!(
                "refusing to touch {}: expected Bundle ID {HOST_BUNDLE_ID}, found {}",
                app.display(),
                info.bundle_id
            );
        }
        Ok(info)
    }

    fn verify_sha256(file: &Path, sha256_file: &Path) -> Result<()> {
        let expected_raw = fs::read_to_string(sha256_file)
            .with_context(|| format!("failed to read {}", sha256_file.display()))?;
        let expected = parse_sha256_file(&expected_raw)
            .with_context(|| format!("invalid SHA-256 checksum file {}", sha256_file.display()))?;
        let file_str = file
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", file.display()))?;
        let output = run_checked(SHASUM, &["-a", "256", file_str], "SHA-256 checksum")?;
        let actual_raw = String::from_utf8_lossy(&output.stdout);
        let actual = parse_sha256_file(&actual_raw)
            .context("could not parse shasum output for downloaded archive")?;
        if actual != expected {
            bail!(
                "SHA-256 mismatch for {}: expected {expected}, got {actual}",
                file.display()
            );
        }
        Ok(())
    }

    fn verify_candidate_bundle(app: &Path, expected_version: &str, allow_dev: bool) -> Result<()> {
        let host = read_bundle_info(app)?;
        if host.bundle_id != HOST_BUNDLE_ID {
            bail!(
                "invalid host Bundle ID: expected {HOST_BUNDLE_ID}, got {}",
                host.bundle_id
            );
        }
        if host.version != expected_version {
            bail!(
                "host version mismatch: expected {expected_version}, got {}",
                host.version
            );
        }

        let appex = appex_path(app);
        if !appex.is_dir() {
            bail!("missing Quick Look extension at {}", appex.display());
        }
        let ext = read_bundle_info(&appex)?;
        if ext.bundle_id != EXT_BUNDLE_ID {
            bail!(
                "invalid extension Bundle ID: expected {EXT_BUNDLE_ID}, got {}",
                ext.bundle_id
            );
        }
        if ext.version != expected_version {
            bail!(
                "extension version mismatch: expected {expected_version}, got {}",
                ext.version
            );
        }
        let ext_point = read_plist_value(
            &appex.join("Contents").join("Info.plist"),
            "NSExtension.NSExtensionPointIdentifier",
        )?;
        if ext_point != "com.apple.quicklook.preview" {
            bail!(
                "invalid NSExtensionPointIdentifier: expected com.apple.quicklook.preview, got {ext_point}"
            );
        }

        let app_str = app
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", app.display()))?;
        let appex_str = appex
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", appex.display()))?;

        run_checked(
            CODESIGN,
            &["--verify", "--deep", "--strict", app_str],
            "code signature verification (host app)",
        )?;
        run_checked(
            CODESIGN,
            &["--verify", "--strict", appex_str],
            "code signature verification (extension)",
        )?;

        for (label, target_str) in [("host app", app_str), ("extension", appex_str)] {
            let output = run_capture(CODESIGN, &["-dv", "--verbose=4", target_str])?;
            let combined = format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            let info = parse_codesign_info(&combined);
            if info.is_adhoc {
                bail!("{label} is ad-hoc signed; refusing to install");
            }
            if allow_dev {
                let valid_dev = info
                    .authorities
                    .iter()
                    .any(|a| a.starts_with("Apple Development:") || a == EXPECTED_AUTHORITY);
                if !valid_dev {
                    bail!(
                        "{label} signer is not Apple Development or expected Developer ID (authorities: {:?})",
                        info.authorities
                    );
                }
            } else {
                if info.team_id.as_deref() != Some(EXPECTED_TEAM_ID) {
                    bail!(
                        "{label} TeamIdentifier mismatch: expected {EXPECTED_TEAM_ID}, got {:?}",
                        info.team_id
                    );
                }
                if !info.authorities.iter().any(|a| a == EXPECTED_AUTHORITY) {
                    bail!(
                        "{label} signer mismatch: expected {EXPECTED_AUTHORITY}, got {:?}",
                        info.authorities
                    );
                }
                if !info.has_hardened_runtime {
                    bail!("{label} is not signed with Hardened Runtime (--options runtime)");
                }
            }
        }
        Ok(())
    }

    fn query_pluginkit(expected_appex: &Path) -> Result<super::PluginStatus> {
        let pluginkit = pluginkit_bin();
        let output = run_capture(&pluginkit, &["-m", "-v", "-D", "-i", EXT_BUNDLE_ID])?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            bail!("pluginkit query failed: {}", stderr.trim());
        }
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(parse_pluginkit_status(
            &text,
            EXT_BUNDLE_ID,
            Some(expected_appex),
        ))
    }

    fn register_app(app: &Path) -> Result<super::PluginStatus> {
        let app_str = app
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", app.display()))?;
        let appex = appex_path(app);
        let appex_str = appex
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", appex.display()))?;

        let lsregister = lsregister_bin();
        let pluginkit = pluginkit_bin();
        let qlmanage = qlmanage_bin();

        run_checked(&lsregister, &["-f", app_str], "LaunchServices registration")?;
        run_checked(&pluginkit, &["-a", appex_str], "pluginkit registration")?;

        // Newer macOS releases may refuse automatic enablement from CLI and
        // require toggling in System Settings; do not fail installation for that.
        let _ = run_capture(&pluginkit, &["-e", "use", "-i", EXT_BUNDLE_ID]);

        let _ = run_capture(&qlmanage, &["-r"]);
        let _ = run_capture(&qlmanage, &["-r", "cache"]);

        let mut status = query_pluginkit(&appex)?;
        for _ in 0..5 {
            if status.registered {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
            status = query_pluginkit(&appex)?;
        }
        if !status.registered {
            bail!(
                "extension {EXT_BUNDLE_ID} at {} was not reported as registered by pluginkit",
                appex.display()
            );
        }
        Ok(status)
    }

    fn read_configured_theme(cli: &Cli) -> String {
        let loaded = config::load(cli).ok();
        let raw = loaded.and_then(|l| l.config.theme);
        resolve_builtin_theme(raw.as_deref()).to_string()
    }

    fn write_settings_file(path: &Path, theme: &str) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
        let content = serialize_settings_json(theme);
        let tmp = path.with_file_name(format!(".settings.json.{}.tmp", std::process::id()));
        fs::write(&tmp, content).with_context(|| format!("failed to write {}", tmp.display()))?;
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(err).with_context(|| format!("failed to replace {}", path.display()));
        }
        Ok(())
    }

    pub fn sync_theme_if_installed(theme_spec: Option<&str>) -> Result<()> {
        let explicit_settings = env::var_os("MHTML_QUICKLOOK_SETTINGS_PATH")
            .filter(|v| !v.is_empty())
            .is_some();
        let installed = app_path()?.is_dir();
        if !installed && !explicit_settings {
            return Ok(());
        }
        let theme = resolve_builtin_theme(theme_spec);
        let path = settings_path()?;
        write_settings_file(&path, theme)
    }

    fn download_file(url: &str, dest: &Path, version: &str, arch_label: &str) -> Result<()> {
        let dest_str = dest
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", dest.display()))?;
        let output = run_capture(CURL, &["-fsSL", "--retry", "2", "--output", dest_str, url])?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("404") || stderr.contains("returned error: 404") {
                bail!(
                    "no Quick Look package found for version v{version} ({arch_label}) at {url}; \
                     refusing to install a different version"
                );
            }
            bail!(
                "failed to download {url} for v{version} ({arch_label}): {}",
                stderr.trim()
            );
        }
        Ok(())
    }

    fn extract_zip(zip_path: &Path, dest_dir: &Path) -> Result<()> {
        let zip_str = zip_path
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", zip_path.display()))?;
        let dest_str = dest_dir
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", dest_dir.display()))?;
        run_checked(DITTO, &["-x", "-k", zip_str, dest_str], "ZIP extraction")?;
        Ok(())
    }

    fn copy_app(src: &Path, dest: &Path) -> Result<()> {
        let src_str = src
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", src.display()))?;
        let dest_str = dest
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", dest.display()))?;
        run_checked(DITTO, &[src_str, dest_str], "copying app bundle")?;
        Ok(())
    }

    fn print_install_summary(
        target: &Path,
        version: &str,
        theme: &str,
        status: &super::PluginStatus,
    ) {
        println!("Installed: {} (v{version})", target.display());
        println!("Theme:     {theme}");
        println!(
            "Registered: {}",
            if status.registered { "yes" } else { "no" }
        );
        println!("Enabled:    {}", if status.enabled { "yes" } else { "no" });
        if !status.enabled {
            println!("\n{SYSTEM_SETTINGS_GUIDE}");
        }
    }

    pub fn install(cli: &Cli, from: Option<&Path>, force: bool) -> Result<()> {
        let version = env!("CARGO_PKG_VERSION");
        let asset = asset_name_for_arch(env::consts::ARCH)?;
        let target_dir = install_dir()?;
        let target = target_dir.join(APP_NAME);
        let theme = read_configured_theme(cli);

        let existing = if target.exists() {
            Some(verify_owned_app(&target)?)
        } else {
            None
        };

        // Same version installed and no explicit --from / --force: skip download.
        if from.is_none()
            && !force
            && let Some(info) = &existing
            && info.version == version
        {
            let path = settings_path()?;
            write_settings_file(&path, &theme)?;
            let mut status = query_pluginkit(&appex_path(&target))?;
            if !status.registered {
                status = register_app(&target)?;
            }
            println!(
                "mhtml Quick Look v{version} is already installed at {} (skipping download).",
                target.display()
            );
            println!("Theme:      {theme}");
            println!(
                "Registered: {}",
                if status.registered { "yes" } else { "no" }
            );
            println!("Enabled:    {}", if status.enabled { "yes" } else { "no" });
            if !status.enabled {
                println!("\n{SYSTEM_SETTINGS_GUIDE}");
            }
            return Ok(());
        }

        let tmp = TempDir::new("mhtml-ql-install")?;
        let candidate_app = match from {
            Some(source) => {
                if !source.exists() {
                    bail!("local Quick Look package not found: {}", source.display());
                }
                if source.is_dir() {
                    let copied = tmp.path().join(APP_NAME);
                    copy_app(source, &copied)?;
                    copied
                } else {
                    let sha_sidecar = PathBuf::from(format!("{}.sha256", source.display()));
                    if sha_sidecar.is_file() {
                        verify_sha256(source, &sha_sidecar)?;
                    }
                    let extracted = tmp.path().join("extracted");
                    fs::create_dir_all(&extracted)?;
                    extract_zip(source, &extracted)?;
                    extracted.join(APP_NAME)
                }
            }
            None => {
                let base = download_base_url();
                let zip_url = format!("{base}/{asset}");
                let sha_url = format!("{zip_url}.sha256");
                let zip_file = tmp.path().join(asset);
                let sha_file = tmp.path().join(format!("{asset}.sha256"));
                println!("Downloading {asset} for v{version}...");
                download_file(&zip_url, &zip_file, version, asset)?;
                download_file(&sha_url, &sha_file, version, asset)?;
                verify_sha256(&zip_file, &sha_file)?;
                let extracted = tmp.path().join("extracted");
                fs::create_dir_all(&extracted)?;
                extract_zip(&zip_file, &extracted)?;
                extracted.join(APP_NAME)
            }
        };

        if !candidate_app.is_dir() {
            bail!(
                "expected {APP_NAME} inside package, not found at {}",
                candidate_app.display()
            );
        }

        let allow_dev = allow_dev_signing(from);
        if allow_dev {
            eprintln!(
                "note: allowing local Apple Development signature (--from + MHTML_QUICKLOOK_ALLOW_DEV_SIGNING)"
            );
        }
        verify_candidate_bundle(&candidate_app, version, allow_dev)?;

        fs::create_dir_all(&target_dir)
            .with_context(|| format!("failed to create {}", target_dir.display()))?;

        let pid = std::process::id();
        let staging = target_dir.join(format!(".{APP_NAME}.staging-{pid}"));
        let backup = target_dir.join(format!(".{APP_NAME}.backup-{pid}"));
        let _ = fs::remove_dir_all(&staging);
        let _ = fs::remove_dir_all(&backup);

        copy_app(&candidate_app, &staging)?;
        let had_existing = existing.is_some();
        if had_existing && let Err(err) = fs::rename(&target, &backup) {
            let _ = fs::remove_dir_all(&staging);
            return Err(err)
                .with_context(|| format!("failed to back up existing {}", target.display()));
        }

        if let Err(err) = fs::rename(&staging, &target) {
            let _ = fs::remove_dir_all(&staging);
            if had_existing && backup.exists() {
                let _ = fs::rename(&backup, &target);
            }
            return Err(err).with_context(|| format!("failed to install {}", target.display()));
        }

        match register_app(&target) {
            Ok(status) => {
                if had_existing {
                    let _ = fs::remove_dir_all(&backup);
                }
                let path = settings_path()?;
                write_settings_file(&path, &theme)?;
                print_install_summary(&target, version, &theme, &status);
                Ok(())
            }
            Err(reg_err) => {
                eprintln!("warning: registration failed; rolling back...");
                let _ = fs::remove_dir_all(&target);
                if had_existing && backup.exists() && fs::rename(&backup, &target).is_ok() {
                    let _ = register_app(&target);
                }
                Err(reg_err)
            }
        }
    }

    pub fn status(cli: &Cli) -> Result<()> {
        let cli_version = env!("CARGO_PKG_VERSION");
        let target = app_path()?;
        let path = settings_path()?;
        let synced_theme = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| super::parse_settings_theme(&raw))
            .unwrap_or_else(|| "auto".to_string());
        let config_theme = read_configured_theme(cli);

        if !target.exists() {
            println!("Install path:      {}", target.display());
            println!("Installed:         no");
            println!("CLI version:       {cli_version}");
            println!("Configured theme:  {config_theme}");
            println!("Synced theme:      {synced_theme}");
            println!("Registered:        no");
            println!("Enabled:           no");
            return Ok(());
        }

        let info = read_bundle_info(&target)?;
        let owner_ok = info.bundle_id == HOST_BUNDLE_ID;
        let plugin = if owner_ok {
            query_pluginkit(&appex_path(&target))?
        } else {
            super::PluginStatus {
                registered: false,
                enabled: false,
            }
        };

        println!("Install path:      {}", target.display());
        println!("Installed:         yes");
        println!("Bundle ID:         {}", info.bundle_id);
        println!("Installed version: {}", info.version);
        println!(
            "CLI version:       {cli_version} ({})",
            if info.version == cli_version {
                "match"
            } else {
                "mismatch — run `mhtml install-quicklook`"
            }
        );
        println!("Configured theme:  {config_theme}");
        println!("Synced theme:      {synced_theme}");
        println!(
            "Registered:        {}",
            if plugin.registered { "yes" } else { "no" }
        );
        println!(
            "Enabled:           {}",
            if plugin.enabled { "yes" } else { "no" }
        );
        if owner_ok && plugin.registered && !plugin.enabled {
            println!("\n{SYSTEM_SETTINGS_GUIDE}");
        }
        Ok(())
    }

    pub fn uninstall() -> Result<()> {
        let target = app_path()?;
        if !target.exists() {
            println!("mhtml Quick Look is not installed at {}.", target.display());
            return Ok(());
        }

        verify_owned_app(&target)?;
        let appex = appex_path(&target);
        let app_str = target
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", target.display()))?;
        let appex_str = appex
            .to_str()
            .with_context(|| format!("non-UTF-8 path: {}", appex.display()))?;

        let pluginkit = pluginkit_bin();
        let lsregister = lsregister_bin();
        let qlmanage = qlmanage_bin();

        let _ = run_capture(&pluginkit, &["-r", appex_str]);
        let _ = run_capture(&lsregister, &["-u", app_str]);
        fs::remove_dir_all(&target)
            .with_context(|| format!("failed to remove {}", target.display()))?;
        let _ = run_capture(&qlmanage, &["-r"]);
        let _ = run_capture(&qlmanage, &["-r", "cache"]);

        let status = query_pluginkit(&appex)?;
        if status.registered {
            bail!(
                "extension {EXT_BUNDLE_ID} still appears registered at {} after uninstall",
                appex.display()
            );
        }

        println!(
            "Uninstalled {} (CLI and config preserved).",
            target.display()
        );
        Ok(())
    }
}

/// Ends the error the Quick Look commands give outside macOS.
#[cfg(not(target_os = "macos"))]
const OTHER_SYSTEMS: &str = if cfg!(windows) {
    "; on Windows, mhtml-windows-setup.exe adds space bar previews to File Explorer: \
     https://github.com/doggy8088/mhtml/releases/latest"
} else {
    ""
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginStatus {
    pub registered: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodesignInfo {
    pub authorities: Vec<String>,
    pub team_id: Option<String>,
    pub is_adhoc: bool,
    pub has_hardened_runtime: bool,
}

/// Maps Rust's `std::env::consts::ARCH` to the macOS Quick Look release asset name.
pub fn asset_name_for_arch(arch: &str) -> Result<&'static str> {
    match arch {
        "aarch64" => Ok("mhtml-quicklook-darwin-arm64.zip"),
        "x86_64" => Ok("mhtml-quicklook-darwin-x64.zip"),
        other => anyhow::bail!("unsupported macOS architecture for Quick Look: {other}"),
    }
}

/// Parses the leading 64-hex-character SHA-256 digest from a `.sha256` file or `shasum` output.
pub fn parse_sha256_file(text: &str) -> Option<String> {
    let token = text.split_whitespace().next()?;
    let lower = token.to_ascii_lowercase();
    (lower.len() == 64 && lower.bytes().all(|b| b.is_ascii_hexdigit())).then_some(lower)
}

/// Parses `codesign -dv --verbose=4` output for signer checks.
pub fn parse_codesign_info(output: &str) -> CodesignInfo {
    let mut info = CodesignInfo::default();
    for line in output.lines() {
        let line = line.trim();
        if let Some(auth) = line.strip_prefix("Authority=") {
            info.authorities.push(auth.trim().to_string());
        } else if let Some(team) = line.strip_prefix("TeamIdentifier=") {
            let team = team.trim();
            if team != "not set" && !team.is_empty() {
                info.team_id = Some(team.to_string());
            }
        } else if let Some(sig) = line.strip_prefix("Signature=") {
            if sig.trim() == "adhoc" {
                info.is_adhoc = true;
            }
        } else if let Some(cd) = line.strip_prefix("CodeDirectory ") {
            if cd.contains("adhoc") {
                info.is_adhoc = true;
            }
            if let Some(idx) = cd.find("flags=") {
                let flags = &cd[idx + "flags=".len()..];
                let flags = flags.split_whitespace().next().unwrap_or("");
                if flags.contains("runtime") {
                    info.has_hardened_runtime = true;
                }
            }
        }
    }
    info
}

/// Parses `pluginkit -m -v -D -i <bundle-id>` output.
pub fn parse_pluginkit_status(
    output: &str,
    bundle_id: &str,
    expected_appex: Option<&Path>,
) -> PluginStatus {
    let expected = expected_appex.map(|p| p.to_string_lossy().into_owned());
    let mut any_match = false;
    let mut enabled_match = false;

    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || !trimmed.contains(bundle_id) {
            continue;
        }
        if let Some(exp) = &expected
            && !trimmed.contains(exp.as_str())
        {
            continue;
        }
        any_match = true;
        if trimmed.starts_with('+') {
            enabled_match = true;
        }
    }

    PluginStatus {
        registered: any_match,
        enabled: enabled_match,
    }
}

/// Restricts Quick Look themes to built-in ones, falling back to `"auto"`.
pub fn resolve_builtin_theme(spec: Option<&str>) -> &'static str {
    let Some(raw) = spec.map(str::trim) else {
        return "auto";
    };
    crate::theme::Theme::built_in_names()
        .find(|name| *name == raw)
        .unwrap_or("auto")
}

/// Produces the minimal JSON file stored in the extension container.
pub fn serialize_settings_json(theme: &str) -> String {
    let safe = resolve_builtin_theme(Some(theme));
    format!("{{\"theme\":\"{safe}\"}}\n")
}

/// Reads `"theme"` from the minimal JSON settings file without adding serde_json.
pub fn parse_settings_theme(raw: &str) -> Option<String> {
    let rest = raw.split_once("\"theme\"")?.1;
    let rest = rest.trim_start().strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let (value, _) = rest.split_once('"')?;
    Some(resolve_builtin_theme(Some(value)).to_string())
}

pub fn install(cli: &Cli, from: Option<&Path>, force: bool) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        macos::install(cli, from, force)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (cli, from, force);
        anyhow::bail!("`mhtml install-quicklook` is only supported on macOS{OTHER_SYSTEMS}")
    }
}

pub fn status(cli: &Cli) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        macos::status(cli)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = cli;
        anyhow::bail!("`mhtml quicklook-status` is only supported on macOS{OTHER_SYSTEMS}")
    }
}

pub fn uninstall() -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        macos::uninstall()
    }
    #[cfg(not(target_os = "macos"))]
    {
        anyhow::bail!("`mhtml uninstall-quicklook` is only supported on macOS{OTHER_SYSTEMS}")
    }
}

pub fn sync_theme_if_installed(theme_spec: Option<&str>) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        macos::sync_theme_if_installed(theme_spec)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = theme_spec;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_macos_architectures_to_release_assets() {
        assert_eq!(
            asset_name_for_arch("aarch64").unwrap(),
            "mhtml-quicklook-darwin-arm64.zip"
        );
        assert_eq!(
            asset_name_for_arch("x86_64").unwrap(),
            "mhtml-quicklook-darwin-x64.zip"
        );
        assert!(asset_name_for_arch("arm").is_err());
    }

    #[test]
    fn parses_sha256_files() {
        let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert_eq!(
            parse_sha256_file(&format!("{digest}  mhtml-quicklook-darwin-arm64.zip\n")).as_deref(),
            Some(digest)
        );
        assert_eq!(
            parse_sha256_file(&digest.to_ascii_uppercase()).as_deref(),
            Some(digest)
        );
        assert!(parse_sha256_file("not-a-hash").is_none());
        assert!(parse_sha256_file("abcd").is_none());
    }

    #[test]
    fn parses_codesign_output() {
        let sample = "\
Executable=/tmp/mhtml Quick Look.app/Contents/MacOS/mhtml Quick Look
Identifier=com.doggy8088.mhtml.quicklook
CodeDirectory v=20500 size=1000 flags=0x10000(runtime) hashes=10+3 location=embedded
Authority=Developer ID Application: Duotify Inc. (XKF69LC6US)
Authority=Developer ID Certification Authority
TeamIdentifier=XKF69LC6US
";
        let info = parse_codesign_info(sample);
        assert_eq!(info.team_id.as_deref(), Some(EXPECTED_TEAM_ID));
        assert!(info.authorities.iter().any(|a| a == EXPECTED_AUTHORITY));
        assert!(info.has_hardened_runtime);
        assert!(!info.is_adhoc);

        let adhoc =
            "Signature=adhoc\nCodeDirectory v=20400 flags=0x2(adhoc)\nTeamIdentifier=not set\n";
        let adhoc_info = parse_codesign_info(adhoc);
        assert!(adhoc_info.is_adhoc);
        assert!(adhoc_info.team_id.is_none());
        assert!(!adhoc_info.has_hardened_runtime);
    }

    #[test]
    fn parses_pluginkit_status_lines() {
        let appex = Path::new(
            "/Users/will/Applications/mhtml Quick Look.app/Contents/PlugIns/mhtml Quick Look Preview.appex",
        );
        let enabled = format!(
            "+    {EXT_BUNDLE_ID}(0.8.0)\tUUID\t2027-01-02\t{}\n",
            appex.display()
        );
        assert_eq!(
            parse_pluginkit_status(&enabled, EXT_BUNDLE_ID, Some(appex)),
            PluginStatus {
                registered: true,
                enabled: true
            }
        );

        let disabled = format!(
            "!    {EXT_BUNDLE_ID}(0.8.0)\tUUID\t2027-01-02\t{}\n",
            appex.display()
        );
        assert_eq!(
            parse_pluginkit_status(&disabled, EXT_BUNDLE_ID, Some(appex)),
            PluginStatus {
                registered: true,
                enabled: false
            }
        );

        let other_path =
            format!("+    {EXT_BUNDLE_ID}(0.8.0)\tUUID\t2027-01-02\t/other/path.appex\n");
        assert_eq!(
            parse_pluginkit_status(&other_path, EXT_BUNDLE_ID, Some(appex)),
            PluginStatus {
                registered: false,
                enabled: false
            }
        );

        assert_eq!(
            parse_pluginkit_status("", EXT_BUNDLE_ID, Some(appex)),
            PluginStatus {
                registered: false,
                enabled: false
            }
        );
    }

    #[test]
    fn resolves_builtin_themes_and_round_trips_settings_json() {
        for name in [
            "auto",
            "light",
            "dark",
            "airmail",
            "majolica",
            "night-market",
        ] {
            assert_eq!(resolve_builtin_theme(Some(name)), name);
            let json = serialize_settings_json(name);
            assert_eq!(parse_settings_theme(&json).as_deref(), Some(name));
        }
        assert_eq!(resolve_builtin_theme(Some("corp")), "auto");
        assert_eq!(resolve_builtin_theme(None), "auto");
        assert_eq!(
            parse_settings_theme("{\"theme\":\"corp\"}").as_deref(),
            Some("auto")
        );
        assert!(parse_settings_theme("invalid").is_none());
    }
}
