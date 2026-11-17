//! Quiet, an open-world co-op stealth game for up to sixteen players (`docs/plans/game-design.md`).
//!
//! For now the skeleton (`docs/specs/architecture.md`): a window on a test ground with the reference character
//! (`docs/specs/characters.md`), or the same app with no window and no GPU (`--headless`, as a dedicated server
//! will run). `--frames` steps one simulation tick an update, as fast as the machine goes, and leaves after that
//! many; `--screenshot` saves the last frame first.

mod character;
mod grass;
mod ground;
mod look;
mod motion;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::app::ScheduleRunnerPlugin;
use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::view::window::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::window::{CursorGrabMode, CursorOptions, PresentMode};
use clap::Parser;

/// The simulation's rate: 30 ticks a second, on the server and in every client's prediction (ADR 0003).
const TICK_HZ: f64 = 30.0;

/// The asset folder, found from the source tree.
/// shortcut: a build run from elsewhere needs the repository beside it; packaging (roadmap P3.7) puts them together.
const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

/// The command line.
#[derive(Parser, Resource, Clone, Debug, Default)]
#[command(version, about)]
struct Args {
    /// No window and no GPU: the simulation alone, as a dedicated server runs it.
    #[arg(long)]
    headless: bool,
    /// Step one tick an update, as fast as the machine goes, and exit after this many ticks (counted once the
    /// character has loaded).
    #[arg(long, value_name = "TICKS")]
    frames: Option<u32>,
    /// With --frames: save the last frame to this PNG, then exit.
    #[arg(long, value_name = "FILE", requires = "frames", conflicts_with = "headless")]
    screenshot: Option<PathBuf>,
    /// Every clip of the character on a soldier of its own, in two rows.
    #[arg(long, conflicts_with = "headless")]
    lineup: bool,
    /// Drive the soldier by a fixed input instead of the keys: "right,forward", each -1 to 1.
    #[arg(
        long = "move",
        value_name = "RIGHT,FORWARD",
        value_parser = parse_move,
        allow_hyphen_values = true,
        conflicts_with_all = ["headless", "lineup"]
    )]
    walk: Option<Vec2>,
    /// With --move: how the soldier holds itself.
    #[arg(long, value_enum, default_value_t, requires = "walk")]
    stance: character::Stance,
    /// With --move: how fast a standing soldier goes.
    #[arg(long, value_enum, default_value_t, requires = "walk")]
    pace: character::Pace,
    /// With --move: the soldier aims its rifle where the view looks, and steps without turning.
    #[arg(long, requires = "walk")]
    aim: bool,
    /// With --move: see the soldier from this many degrees round it (90: from its right side).
    #[arg(long, value_name = "DEGREES", default_value_t = 0.0, requires = "walk", allow_hyphen_values = true)]
    orbit: f32,
}

fn parse_move(text: &str) -> Result<Vec2, String> {
    let (right, forward) = text.split_once(',').ok_or("expected RIGHT,FORWARD")?;
    let number = |s: &str| s.trim().parse::<f32>().map_err(|e| format!("{s}: {e}")).map(|v| v.clamp(-1.0, 1.0));
    Ok(Vec2::new(number(right)?, number(forward)?))
}

/// Simulation ticks run so far, and when an unattended run was half done: its second half is timed, past the
/// loading and compiling of its first frames.
#[derive(Resource, Default)]
struct Ticks(u32, Option<Instant>);

fn main() -> AppExit {
    match app(Args::parse()) {
        Ok(mut app) => app.run(),
        Err(error) => {
            eprintln!("quiet: {error}");
            AppExit::error()
        }
    }
}

fn app(args: Args) -> Result<App, String> {
    let mut app = App::new();
    if args.headless {
        // Unattended, as fast as it goes; a server, one update a tick rather than a spinning core.
        let wait = if args.frames.is_some() { Duration::ZERO } else { Duration::from_secs_f64(1.0 / TICK_HZ) };
        app.add_plugins((MinimalPlugins.set(ScheduleRunnerPlugin::run_loop(wait)), LogPlugin::default()));
    } else {
        let clips = character::read_clips(Path::new(ASSETS))?;
        // An unattended run draws as fast as it can, so its frame time is the machine's, not the screen's.
        let present_mode = if args.frames.is_some() { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync };
        // A window someone sits at holds the cursor, so the mouse looks round; an unattended one leaves it be.
        let cursor = if args.frames.is_some() {
            CursorOptions::default()
        } else {
            CursorOptions { grab_mode: CursorGrabMode::Locked, visible: false, ..default() }
        };
        let window = Window { title: "Quiet".into(), present_mode, ..default() };
        app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin { primary_window: Some(window), primary_cursor_options: Some(cursor), ..default() })
                .set(AssetPlugin { file_path: ASSETS.into(), ..default() })
                // A screenshot waits for every pipeline, or it leaves out whatever is still compiling.
                .set(RenderPlugin { synchronous_pipeline_compilation: args.screenshot.is_some(), ..default() }),
        )
        .add_plugins((look::plugin, ground::plugin, grass::plugin));
        let show = if args.lineup {
            character::Show::Lineup
        } else {
            let orbit = args.orbit.to_radians();
            character::Show::Drive { input: args.walk, stance: args.stance, pace: args.pace, aim: args.aim, orbit }
        };
        character::plugin(&mut app, clips, show);
    }
    // An unattended run counts from when the character has loaded, so its pictures are of the same moment.
    let loaded = not(resource_exists::<character::Loading>);
    app.insert_resource(Time::<Fixed>::from_hz(TICK_HZ))
        .init_resource::<Ticks>()
        .add_systems(FixedUpdate, count_tick.run_if(loaded));
    if args.frames.is_some() {
        app.insert_resource(TimeUpdateStrategy::FixedTimesteps(1)).add_systems(FixedUpdate, end_run.after(count_tick));
    }
    app.insert_resource(args);
    Ok(app)
}

fn count_tick(args: Res<Args>, mut ticks: ResMut<Ticks>) {
    ticks.0 += 1;
    if Some(ticks.0) == args.frames.map(|frames| frames / 2) {
        ticks.1 = Some(Instant::now());
    }
}

/// At the last tick of an unattended run: leave, after saving the frame if asked.
fn end_run(args: Res<Args>, ticks: Res<Ticks>, mut commands: Commands, mut exit: MessageWriter<AppExit>) {
    if Some(ticks.0) != args.frames {
        return;
    }
    // One update a tick, so the second half's time is that many frames'.
    let timed = (ticks.0 - ticks.0 / 2).max(1) as f32;
    let frame = ticks.1.map_or(0.0, |half| half.elapsed().as_secs_f32() * 1000.0 / timed);
    info!("ran {} ticks, {frame:.2} ms a frame", ticks.0);
    match &args.screenshot {
        // `save_to_disk` writes the file inside its observer, so the one after it leaves once it is written.
        Some(path) => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone())).observe(
                |_: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                    exit.write(AppExit::Success);
                },
            );
        }
        None => {
            exit.write(AppExit::Success);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unattended_run_ends_on_its_last_tick() {
        let mut app = app(Args { headless: true, frames: Some(3), ..Args::default() }).expect("a headless app");
        app.finish();
        app.cleanup();
        let mut updates = 0;
        while app.should_exit().is_none() {
            app.update();
            updates += 1;
            assert!(updates < 10, "a three-tick run is still going after {updates} updates");
        }
        assert_eq!(app.world().resource::<Ticks>().0, 3);
    }

    #[test]
    fn a_move_is_right_then_forward_and_clamped() {
        assert_eq!(parse_move("0.5,-2"), Ok(Vec2::new(0.5, -1.0)));
        assert!(parse_move("forward").is_err());
    }
}
