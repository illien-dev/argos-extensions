//! The Rust plugin: rust-analyzer, the one on the `PATH` when there is a real one, else
//! the latest release of `rust-lang/rust-analyzer` for the platform, downloaded into the
//! plugin's work folder.
//!
//! A `rust-analyzer` in a `.cargo\bin` folder is rustup's proxy: it runs only when the
//! `rust-analyzer` component of the toolchain is installed, and fails otherwise, which a
//! plugin cannot find out without running it. Such a one is passed over and a release is
//! downloaded instead.

use argos_extension_api::{self as api, Architecture, Command, LanguageServerId, Os, Worktree};

const REPO: &str = "rust-lang/rust-analyzer";
/// The folders of downloaded releases start with this, followed by the release's tag.
const FOLDER_PREFIX: &str = "rust-analyzer-";

struct Rust {
    /// The program found or downloaded in this run.
    cached: Option<String>,
}

/// Whether `path` is rustup's proxy rather than a rust-analyzer of its own.
fn is_rustup_proxy(path: &str) -> bool {
    let lower = path.replace('\\', "/").to_lowercase();
    lower.contains("/.cargo/bin/")
}

/// The release asset for the platform, and how it is packed.
fn asset_name() -> api::Result<(String, api::DownloadedFileType)> {
    let (os, arch) = api::current_platform();
    let arch = match arch {
        Architecture::Aarch64 => "aarch64",
        Architecture::X8664 => "x86_64",
        Architecture::X86 => return Err("rust-analyzer has no release for 32-bit x86".into()),
    };
    Ok(match os {
        Os::Windows => (
            format!("rust-analyzer-{arch}-pc-windows-msvc.zip"),
            api::DownloadedFileType::Zip,
        ),
        Os::Mac => (
            format!("rust-analyzer-{arch}-apple-darwin.gz"),
            api::DownloadedFileType::Gzip,
        ),
        Os::Linux => (
            format!("rust-analyzer-{arch}-unknown-linux-gnu.gz"),
            api::DownloadedFileType::Gzip,
        ),
    })
}

impl Rust {
    fn download(&mut self, id: &LanguageServerId) -> api::Result<String> {
        api::set_language_server_installation_status(
            id,
            &api::LanguageServerInstallationStatus::CheckingForUpdate,
        );
        let release = api::latest_github_release(
            REPO,
            api::GithubReleaseOptions {
                require_assets: true,
                pre_release: false,
            },
        )?;
        let (name, kind) = asset_name()?;
        let asset = release
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .ok_or_else(|| format!("release {} of {REPO} has no {name}", release.version))?;
        let folder = format!("{FOLDER_PREFIX}{}", release.version);
        let (relative, file) = match kind {
            api::DownloadedFileType::Zip => (format!("{folder}/rust-analyzer.exe"), folder.clone()),
            _ => (
                format!("{folder}/rust-analyzer"),
                format!("{folder}/rust-analyzer"),
            ),
        };
        if std::fs::metadata(&relative).is_err() {
            api::set_language_server_installation_status(
                id,
                &api::LanguageServerInstallationStatus::Downloading,
            );
            api::download_file(&asset.download_url, &file, kind)?;
            api::make_file_executable(&relative)?;
            // Older releases are of no use any more.
            if let Ok(entries) = std::fs::read_dir(".") {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.starts_with(FOLDER_PREFIX) && name != folder {
                        let _ = std::fs::remove_dir_all(entry.path());
                    }
                }
            }
        }
        api::set_language_server_installation_status(
            id,
            &api::LanguageServerInstallationStatus::None,
        );
        Ok(format!("{}/{relative}", api::work_dir()))
    }
}

impl api::Extension for Rust {
    fn new() -> Self {
        Rust { cached: None }
    }

    fn language_server_command(
        &mut self,
        id: &LanguageServerId,
        _worktree: &Worktree,
    ) -> api::Result<Command> {
        let program = match &self.cached {
            Some(program) => program.clone(),
            None => {
                let on_path = api::which("rust-analyzer").filter(|path| !is_rustup_proxy(path));
                let program = match on_path {
                    Some(path) => path,
                    None => self.download(id).inspect_err(|why| {
                        api::set_language_server_installation_status(
                            id,
                            &api::LanguageServerInstallationStatus::Failed(why.clone()),
                        );
                    })?,
                };
                self.cached = Some(program.clone());
                program
            }
        };
        Ok(Command {
            command: program,
            args: Vec::new(),
            env: Vec::new(),
        })
    }
}

api::register_extension!(Rust);
