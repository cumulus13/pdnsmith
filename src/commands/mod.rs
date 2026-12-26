mod admin;
mod dnssec;
mod record;
mod zone;

use std::io::{IsTerminal, Write};

use clap::CommandFactory;
use serde_json::Value;

use crate::{
    Error, Result,
    cli::{Cli, Command, Format, ProfileCmd},
    client::Client,
    config, dns, output,
};

/// State shared by all commands that talk to the server.
pub(crate) struct Ctx {
    pub client: Client,
    pub format: Format,
    yes: bool,
}

impl Ctx {
    pub fn show(&self, value: &Value, columns: &[&str]) -> Result<()> {
        output::render(self.format, value, columns)
    }

    /// Reports the outcome of a write. `None` means dry run.
    pub fn done(&self, reply: Option<Value>, message: &str) -> Result<()> {
        match reply {
            None => Ok(()),
            Some(Value::Null) => {
                eprintln!("{message}");
                Ok(())
            }
            Some(value) => self.show(&value, &[]),
        }
    }

    pub fn confirm(&self, action: &str) -> Result<()> {
        if self.yes || self.client.dry_run {
            return Ok(());
        }
        if !std::io::stdin().is_terminal() {
            return Err(Error::Usage(format!("refusing to {action} without --yes")));
        }
        eprint!("Really {action}? [y/N] ");
        std::io::stderr().flush()?;
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer)?;
        if matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            Ok(())
        } else {
            Err(Error::Aborted)
        }
    }

    /// The URL safe id of a zone. Unusual names are looked up on the server.
    pub fn zone_id(&self, zone: &str) -> Result<String> {
        let name = dns::fqdn(zone);
        let simple = name != "."
            && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        if simple {
            return Ok(name);
        }
        let list = self.client.get(&self.client.path(&["zones"]), &[("zone", &name)])?;
        list[0]["id"].as_str().map(str::to_owned).ok_or(Error::Api {
            status: 404,
            message: format!("zone {name} not found"),
        })
    }
}

pub fn run(cli: Cli) -> Result<()> {
    let Cli { global, command } = cli;
    match command {
        Command::Completions { shell } => {
            let mut out = Vec::new();
            clap_complete::generate(shell, &mut Cli::command(), "pdnsmith", &mut out);
            std::io::stdout().write_all(&out)?;
            Ok(())
        }
        Command::Man => {
            clap_mangen::Man::new(Cli::command()).render(&mut std::io::stdout())?;
            Ok(())
        }
        Command::Profile(ProfileCmd::Path) => {
            let path = config::path(&global)
                .ok_or_else(|| Error::Config("no home directory".into()))?;
            output::line(&path.display().to_string())
        }
        Command::Profile(ProfileCmd::List) => {
            for name in config::load(&global)?.profiles.keys() {
                output::line(&output::clean(name))?;
            }
            Ok(())
        }
        command => {
            let settings = config::resolve(&global)?;
            let client = Client::new(&settings, global.retries, global.dry_run, global.verbose)?;
            let ctx = Ctx { client, format: global.output, yes: global.yes };
            dispatch(&ctx, command)
        }
    }
}

fn dispatch(ctx: &Ctx, command: Command) -> Result<()> {
    match command {
        Command::Zone(c) => zone::run(ctx, c),
        Command::Record(c) => record::run(ctx, c),
        Command::Dnssec(c) => dnssec::run(ctx, c),
        other => admin::run(ctx, other),
    }
}
