//! Prints the `OpenAPI` document of the API as deterministic JSON on stdout.

use std::io::Write;

use anyhow::Context;

fn main() -> anyhow::Result<()> {
    let json =
        rauction_api::openapi().to_pretty_json().context("serializing the OpenAPI document")?;
    let mut out = std::io::stdout().lock();
    writeln!(out, "{json}").context("writing the document")?;
    Ok(())
}
