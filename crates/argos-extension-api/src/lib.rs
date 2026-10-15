//! The API of argos language plugins.
//!
//! A plugin is a Rust crate of type `cdylib` built for `wasm32-wasip2`. It implements
//! [`Extension`] and names its type with [`register_extension!`]. argos loads it in a
//! sandbox that sees only the plugin's work folder, and asks it how to start the
//! language servers its `extension.toml` lists.
//!
//! The shape follows `zed_extension_api` (Apache-2.0), so a Zed language plugin ports
//! with few changes; see NOTICE.

use std::sync::{Mutex, OnceLock};

pub use serde_json;

#[allow(clippy::all, missing_docs, unsafe_op_in_unsafe_fn)]
mod wit {
    wit_bindgen::generate!({
        path: "wit",
        world: "extension",
        skip: ["init-extension"],
    });
}

pub use wit::argos::extension::common::{Command, EnvVars};
pub use wit::argos::extension::github::{
    latest_github_release, GithubRelease, GithubReleaseAsset, GithubReleaseOptions,
};
pub use wit::argos::extension::nodejs::{npm_install_package, npm_package_installed_version};
pub use wit::argos::extension::platform::{current_platform, Architecture, Os};
pub use wit::{
    download_file, make_file_executable, which, DownloadedFileType,
    LanguageServerInstallationStatus, Worktree,
};

/// What a plugin's functions return.
pub type Result<T, E = String> = core::result::Result<T, E>;

/// The id of a language server, as the plugin's `extension.toml` names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LanguageServerId(pub String);

impl LanguageServerId {
    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for LanguageServerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Tells the owner where the installation of a language server stands.
pub fn set_language_server_installation_status(
    language_server_id: &LanguageServerId,
    status: &LanguageServerInstallationStatus,
) {
    wit::set_language_server_installation_status(&language_server_id.0, status)
}

/// The absolute path, on the host, of the plugin's work folder. Inside the sandbox the
/// same folder is `/`, and relative paths are relative to it: download to `"x"`, and
/// start `work_dir() + "/x"`.
pub fn work_dir() -> String {
    std::env::var("ARGOS_WORK_DIR").unwrap_or_default()
}

/// A language plugin.
pub trait Extension: Send {
    /// A new instance of the plugin. Called once, when argos loads it.
    fn new() -> Self
    where
        Self: Sized;

    /// The command that starts the language server `language_server_id` for the folder
    /// of `worktree`.
    fn language_server_command(
        &mut self,
        language_server_id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        let _ = worktree;
        Err(format!(
            "language server {language_server_id} is not defined"
        ))
    }

    /// The `initializationOptions` the server is started with.
    fn language_server_initialization_options(
        &mut self,
        _language_server_id: &LanguageServerId,
        _worktree: &Worktree,
    ) -> Result<Option<serde_json::Value>> {
        Ok(None)
    }

    /// The settings the server reads with `workspace/configuration`.
    fn language_server_workspace_configuration(
        &mut self,
        _language_server_id: &LanguageServerId,
        _worktree: &Worktree,
    ) -> Result<Option<serde_json::Value>> {
        Ok(None)
    }
}

impl Worktree {
    /// The path of a program on the `PATH` ([`which`]); kept here as well because
    /// that is where `zed_extension_api` has it.
    pub fn which(&self, binary_name: &str) -> Option<String> {
        which(binary_name)
    }
}

/// Names the plugin's type. Use it once, at the root of the plugin crate.
#[macro_export]
macro_rules! register_extension {
    ($extension_type:ty) => {
        #[export_name = "init-extension"]
        pub extern "C" fn __argos_init_extension() {
            $crate::register_extension(|| {
                ::std::boxed::Box::new(<$extension_type as $crate::Extension>::new())
            });
        }
    };
}

static EXTENSION: OnceLock<Mutex<Box<dyn Extension>>> = OnceLock::new();

#[doc(hidden)]
pub fn register_extension(build: fn() -> Box<dyn Extension>) {
    let _ = EXTENSION.set(Mutex::new(build()));
}

fn with_extension<T>(run: impl FnOnce(&mut dyn Extension) -> Result<T>) -> Result<T> {
    let Some(extension) = EXTENSION.get() else {
        return Err("the plugin was not initialized (register_extension! is missing)".into());
    };
    let mut extension = extension.lock().unwrap_or_else(|p| p.into_inner());
    run(extension.as_mut())
}

struct Component;

impl wit::Guest for Component {
    fn language_server_command(language_server_id: String, worktree: &Worktree) -> Result<Command> {
        let id = LanguageServerId(language_server_id);
        with_extension(|extension| extension.language_server_command(&id, worktree))
    }

    fn language_server_initialization_options(
        language_server_id: String,
        worktree: &Worktree,
    ) -> Result<Option<String>> {
        let id = LanguageServerId(language_server_id);
        with_extension(|extension| {
            Ok(extension
                .language_server_initialization_options(&id, worktree)?
                .map(|value| value.to_string()))
        })
    }

    fn language_server_workspace_configuration(
        language_server_id: String,
        worktree: &Worktree,
    ) -> Result<Option<String>> {
        let id = LanguageServerId(language_server_id);
        with_extension(|extension| {
            Ok(extension
                .language_server_workspace_configuration(&id, worktree)?
                .map(|value| value.to_string()))
        })
    }
}

wit::export!(Component with_types_in wit);
