#[path = "../update.rs"]
mod update;

fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("--update") => update::run(),
        Some("--version") => {
            // apply() starts the newly installed executable with these same arguments.
            anyhow::ensure!(update::apply()?, "no pending update");
            Ok(())
        }
        _ => anyhow::bail!("unexpected arguments"),
    }
}
