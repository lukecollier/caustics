use std::process::ExitCode;

use crate::server::Server;

mod server;
use anyhow::*;
use smol::LocalExecutor;

fn main() -> Result<ExitCode> {
    let mut server = Server::new()?;
    let executor = LocalExecutor::<'static>::new();
    server.run_smol(executor);
    Ok(ExitCode::SUCCESS)
}
