use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bevy::prelude::*;

use crate::app::match_flow::{GameState, MatchClock};
use crate::app::settings::game_data_directory;
use crate::missions::levels::ActiveLevel;

const LOOK_EVERY: Duration = Duration::from_secs(1);
/// Counted in looks and not by the clock, so a computer waking from sleep does not pass for a frozen game.
const LOOKS_UNTIL_FROZEN: u32 = 10;
const KEPT_REPORTS: usize = 5;

static FRAMES: AtomicU64 = AtomicU64::new(0);
static LAST_SCENE: Mutex<String> = Mutex::new(String::new());

pub fn count_frame() {
    FRAMES.fetch_add(1, Ordering::Relaxed);
}

/// What a report says was going on; a frozen game can no longer be asked.
pub fn note_the_scene(
    state: Res<State<GameState>>,
    level: Option<Res<ActiveLevel>>,
    clock: Option<Res<MatchClock>>,
    entities: Query<()>,
) {
    let mut scene = format!("{:?}, {} entities", state.get(), entities.iter().len());
    if let Some(level) = level {
        scene += &format!(", level \"{}\", {:?}", level.0.name, level.0.season);
    }
    if let Some(clock) = clock {
        scene += &format!(", {:.0} s into the match", clock.elapsed_secs);
    }
    if let Ok(mut last) = LAST_SCENE.lock() {
        *last = scene;
    }
}

#[derive(PartialEq, Eq, Debug)]
enum Sighting {
    Fine,
    JustFroze,
    Recovered { after_looks: u32 },
}

#[derive(Default)]
struct FreezeWatch {
    frames_before: u64,
    looks_without_a_frame: u32,
}

impl FreezeWatch {
    fn look(&mut self, frames: u64) -> Sighting {
        // Starting up takes as long as it takes: watching begins with the first frame.
        if frames == 0 {
            return Sighting::Fine;
        }
        if frames != self.frames_before {
            self.frames_before = frames;
            let after_looks = std::mem::take(&mut self.looks_without_a_frame);
            return if after_looks >= LOOKS_UNTIL_FROZEN {
                Sighting::Recovered { after_looks }
            } else {
                Sighting::Fine
            };
        }
        self.looks_without_a_frame += 1;
        if self.looks_without_a_frame == LOOKS_UNTIL_FROZEN {
            Sighting::JustFroze
        } else {
            Sighting::Fine
        }
    }
}

/// A freeze is no crash and leaves no backtrace, so a thread of its own notices that frames stopped coming and
/// writes a report into the game's data directory.
pub fn report_freezes() {
    let watching = std::thread::Builder::new()
        .name("freeze watch".into())
        .spawn(|| {
            let mut watch = FreezeWatch::default();
            let mut report = None;
            loop {
                std::thread::sleep(LOOK_EVERY);
                match watch.look(FRAMES.load(Ordering::Relaxed)) {
                    Sighting::Fine => {}
                    Sighting::JustFroze => {
                        report = write_report(&game_data_directory())
                            .inspect(|path| {
                                eprintln!("The game froze; see {}", path.display());
                            })
                            .inspect_err(|error| {
                                eprintln!("The game froze and no report could be written: {error}");
                            })
                            .ok();
                    }
                    Sighting::Recovered { after_looks } => {
                        if let Some(path) = report.take() {
                            let note =
                                format!("\nThe game went on after at least {after_looks} s.\n");
                            let _ = append(&path, note.as_bytes());
                        }
                    }
                }
            }
        });
    if let Err(error) = watching {
        eprintln!("Freezes will not be reported: {error}");
    }
}

fn write_report(directory: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(directory)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let scene = LAST_SCENE
        .try_lock()
        .map_or_else(|_| "unknown".into(), |scene| scene.clone());
    let path = directory.join(format!("freeze-{stamp:012}.txt"));
    let summary = format!(
        "Rimefront {} on {} {}\nFrozen at {stamp} (Unix time) after {} frames, none for {} s\n{scene}\n\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        FRAMES.load(Ordering::Relaxed),
        LOOKS_UNTIL_FROZEN,
    );
    std::fs::write(&path, summary)?;
    let stacks = stacks_of_all_threads(&path.with_extension("sample"))
        .unwrap_or_else(|error| format!("No stacks: {error}\n").into_bytes());
    append(&path, &stacks)?;
    remove_old_reports(directory);
    Ok(path)
}

fn append(path: &Path, text: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::OpenOptions::new()
        .append(true)
        .open(path)?
        .write_all(text)
}

/// Taken from outside by the system's own tool: a signal handler walking the stack could deadlock a game that
/// was only slow.
#[cfg(target_os = "macos")]
fn stacks_of_all_threads(scratch: &Path) -> std::io::Result<Vec<u8>> {
    const SAMPLED_SECS: &str = "2";
    let sampled = std::process::Command::new("/usr/bin/sample")
        .args([&std::process::id().to_string(), SAMPLED_SECS, "-file"])
        .arg(scratch)
        .output()?;
    let stacks = std::fs::read(scratch)
        .map_err(|_| std::io::Error::other(String::from_utf8_lossy(&sampled.stderr).into_owned()));
    let _ = std::fs::remove_file(scratch);
    stacks
}

#[cfg(not(target_os = "macos"))]
fn stacks_of_all_threads(_scratch: &Path) -> std::io::Result<Vec<u8>> {
    Err(std::io::Error::other("only taken on macOS"))
}

fn remove_old_reports(directory: &Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    let mut reports: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("freeze-") && name.ends_with(".txt"))
        })
        .collect();
    reports.sort();
    let outdated = reports.len().saturating_sub(KEPT_REPORTS);
    for report in &reports[..outdated] {
        let _ = std::fs::remove_file(report);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_freeze_is_reported_once_and_its_end_noticed() {
        let mut watch = FreezeWatch::default();
        assert_eq!(watch.look(5), Sighting::Fine);
        let sightings: Vec<Sighting> = (0..30).map(|_| watch.look(5)).collect();
        let froze = |sighting: &&Sighting| **sighting == Sighting::JustFroze;
        assert_eq!(sightings.iter().filter(froze).count(), 1);
        assert_eq!(watch.look(6), Sighting::Recovered { after_looks: 30 });
        assert_eq!(watch.look(7), Sighting::Fine);
    }

    #[test]
    fn a_slow_start_and_a_short_stall_are_no_freeze() {
        let mut watch = FreezeWatch::default();
        for _ in 0..60 {
            assert_eq!(watch.look(0), Sighting::Fine);
        }
        for frame in 1..5 {
            for _ in 0..LOOKS_UNTIL_FROZEN {
                assert_eq!(watch.look(frame), Sighting::Fine);
            }
        }
    }

    #[test]
    fn only_the_newest_reports_are_kept() {
        let directory =
            std::env::temp_dir().join(format!("rimefront-freeze-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        for stamp in 0..KEPT_REPORTS + 2 {
            std::fs::write(directory.join(format!("freeze-{stamp:012}.txt")), "").unwrap();
        }
        std::fs::write(directory.join("settings.json"), "").unwrap();
        remove_old_reports(&directory);
        assert!(!directory.join("freeze-000000000001.txt").exists());
        assert!(directory.join("freeze-000000000002.txt").exists());
        assert!(directory.join("settings.json").exists());
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
