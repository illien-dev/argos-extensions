//! The TypeScript and JavaScript plugin: `typescript-language-server` over `tsserver`,
//! both installed with npm into the plugin's work folder, run with the Node.js on the
//! `PATH`.

use argos_extension_api::{self as api, Command, LanguageServerId, Worktree};

const SERVER_PACKAGE: &str = "typescript-language-server";
const TYPESCRIPT_PACKAGE: &str = "typescript";
/// The TypeScript the server runs on: the 6 line, the last with `tsserver.js`
/// (TypeScript 7 is the native compiler, which typescript-language-server cannot use).
const TYPESCRIPT_VERSION: &str = "6";
/// The server's entry point, inside the work folder.
const SERVER_SCRIPT: &str = "node_modules/typescript-language-server/lib/cli.mjs";

struct TypeScript {
    /// Whether the packages were found or installed in this run.
    installed: bool,
}

impl TypeScript {
    fn install(&mut self, id: &LanguageServerId) -> api::Result<()> {
        if self.installed {
            return Ok(());
        }
        let server_missing = api::npm_package_installed_version(SERVER_PACKAGE)?.is_none();
        let typescript_fits = api::npm_package_installed_version(TYPESCRIPT_PACKAGE)?
            .is_some_and(|version| version.split('.').next() == Some(TYPESCRIPT_VERSION));
        if server_missing || !typescript_fits {
            api::set_language_server_installation_status(
                id,
                &api::LanguageServerInstallationStatus::Downloading,
            );
            let installed = api::npm_install_package(SERVER_PACKAGE, "latest").and_then(|()| {
                api::npm_install_package(TYPESCRIPT_PACKAGE, TYPESCRIPT_VERSION)
            });
            if let Err(why) = installed {
                api::set_language_server_installation_status(
                    id,
                    &api::LanguageServerInstallationStatus::Failed(why.clone()),
                );
                return Err(why);
            }
        }
        api::set_language_server_installation_status(
            id,
            &api::LanguageServerInstallationStatus::None,
        );
        self.installed = true;
        Ok(())
    }
}

impl api::Extension for TypeScript {
    fn new() -> Self {
        TypeScript { installed: false }
    }

    fn language_server_command(
        &mut self,
        id: &LanguageServerId,
        _worktree: &Worktree,
    ) -> api::Result<Command> {
        let node = api::which("node")
            .ok_or("Node.js is not on the PATH: install it to use the TypeScript plugin")?;
        self.install(id)?;
        Ok(Command {
            command: node,
            args: vec![
                format!("{}/{SERVER_SCRIPT}", api::work_dir()),
                "--stdio".into(),
            ],
            env: Vec::new(),
        })
    }

    fn language_server_initialization_options(
        &mut self,
        _id: &LanguageServerId,
        _worktree: &Worktree,
    ) -> api::Result<Option<api::serde_json::Value>> {
        // The TypeScript installed beside the server, unless the project has its own
        // (`typescript-language-server` prefers the workspace's).
        Ok(Some(api::serde_json::json!({
            "hostInfo": "argos",
            "tsserver": {
                "fallbackPath": format!("{}/node_modules/typescript/lib", api::work_dir())
            }
        })))
    }
}

api::register_extension!(TypeScript);
