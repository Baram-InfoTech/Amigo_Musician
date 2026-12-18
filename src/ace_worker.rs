//! The app and the command-line examples use the same MIDI importer, AMI checks and renderer.
#[path = "../runtime/examples/ami_match.rs"]
mod ami_match;
#[path = "../runtime/examples/midi_score.rs"]
mod midi_score;
#[path = "../runtime/examples/render_arrangement.rs"]
mod render_arrangement;

pub fn run() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(2);
    match args
        .next()
        .and_then(|name| name.into_string().ok())
        .as_deref()
    {
        Some("midi_score") => midi_score::run(args),
        Some("ami_match") => ami_match::run(args),
        Some("render_arrangement") => render_arrangement::run(args),
        _ => anyhow::bail!("Unknown arrangement worker"),
    }
}
