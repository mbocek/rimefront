use bevy::diagnostic::{
    DiagnosticsStore, EntityCountDiagnosticsPlugin, FrameTimeDiagnosticsPlugin,
    SystemInformationDiagnosticsPlugin,
};
use bevy::prelude::*;

use crate::app::settings::GameSettings;
use crate::sim::components::Unit;
use crate::ui::key_bindings::Action;
use crate::ui::sidebar::{SIDEBAR_WIDTH, UiFonts};
use crate::ui::theme::{BODY, FRAME, PANEL, TEXT_MAIN};

const REFRESH_SECS: f32 = 0.25;
const RENDER_ROOT: &str = "render";
const GPU_ELAPSED: &str = "elapsed_gpu";

#[derive(Component)]
pub struct PerformanceOverlay;

#[derive(Component)]
pub struct PerformanceText;

pub fn spawn_performance_overlay(commands: &mut Commands, fonts: &UiFonts) {
    commands
        .spawn((
            PerformanceOverlay,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                right: Val::Px(SIDEBAR_WIDTH + 12.0),
                padding: UiRect::all(Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(PANEL.with_alpha(0.85)),
            BorderColor::all(FRAME),
            Pickable::IGNORE,
            Visibility::Hidden,
        ))
        .with_children(|panel| {
            panel.spawn((
                PerformanceText,
                fonts.text("", BODY, TEXT_MAIN),
                Pickable::IGNORE,
            ));
        });
}

pub fn toggle_performance_overlay(
    keys: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<GameSettings>,
) {
    if settings
        .keys
        .just_pressed(&keys, Action::PerformanceOverlay)
    {
        settings.performance_overlay = !settings.performance_overlay;
    }
}

fn smoothed(
    diagnostics: &DiagnosticsStore,
    path: &bevy::diagnostic::DiagnosticPath,
) -> Option<f64> {
    diagnostics
        .get(path)
        .and_then(|diagnostic| diagnostic.smoothed())
}

/// Sums the GPU time of the top-level render passes; nested passes are already included in their parents.
fn gpu_frame_millis(diagnostics: &DiagnosticsStore) -> Option<f64> {
    let top_level_passes: Vec<f64> = diagnostics
        .iter()
        .filter(|diagnostic| {
            let components: Vec<&str> = diagnostic.path().components().collect();
            components.len() == 3 && components[0] == RENDER_ROOT && components[2] == GPU_ELAPSED
        })
        .filter_map(|diagnostic| diagnostic.smoothed())
        .collect();
    (!top_level_passes.is_empty()).then(|| top_level_passes.iter().sum())
}

/// What the game process has used, read from the kernel where Bevy's system information has nothing.
#[cfg(target_os = "macos")]
mod own_usage {
    use std::time::Instant;

    pub struct CpuClock {
        cpu_secs: f64,
        at: Instant,
    }

    fn resource_usage() -> libc::rusage {
        // SAFETY: getrusage only writes the struct it is given.
        unsafe {
            let mut usage: libc::rusage = std::mem::zeroed();
            libc::getrusage(libc::RUSAGE_SELF, &mut usage);
            usage
        }
    }

    fn seconds(time: libc::timeval) -> f64 {
        time.tv_sec as f64 + time.tv_usec as f64 / 1e6
    }

    /// The share of all cores the game used since `last`, in percent, as Bevy reports it elsewhere.
    pub fn cpu_percent(last: &mut Option<CpuClock>) -> Option<f64> {
        let usage = resource_usage();
        let now = CpuClock {
            cpu_secs: seconds(usage.ru_utime) + seconds(usage.ru_stime),
            at: Instant::now(),
        };
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let percent = last.as_ref().map(|before| {
            let wall = now.at.duration_since(before.at).as_secs_f64().max(1e-3);
            (now.cpu_secs - before.cpu_secs) / wall / cores * 100.0
        });
        *last = Some(now);
        percent
    }

    /// The memory the game holds now; `None` when the kernel does not tell.
    pub fn resident_memory_gib() -> Option<f64> {
        let mut count = libc::MACH_TASK_BASIC_INFO_COUNT;
        // SAFETY: task_info writes at most `count` words into the zeroed struct it is given.
        let (status, info) = unsafe {
            let mut info: libc::mach_task_basic_info = std::mem::zeroed();
            #[allow(deprecated)]
            let task = libc::mach_task_self();
            let status = libc::task_info(
                task,
                libc::MACH_TASK_BASIC_INFO,
                (&raw mut info).cast(),
                &mut count,
            );
            (status, info)
        };
        (status == libc::KERN_SUCCESS)
            .then(|| info.resident_size as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

pub fn refresh_performance_overlay(
    #[cfg(target_os = "macos")] mut cpu_clock: Local<Option<own_usage::CpuClock>>,
    time: Res<Time<Real>>,
    settings: Res<GameSettings>,
    diagnostics: Res<DiagnosticsStore>,
    mut countdown: Local<f32>,
    units: Query<(), With<Unit>>,
    mut overlays: Query<&mut Visibility, With<PerformanceOverlay>>,
    mut texts: Query<&mut Text, With<PerformanceText>>,
) {
    for mut visibility in &mut overlays {
        *visibility = if settings.performance_overlay {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    *countdown -= time.delta_secs();
    if !settings.performance_overlay || *countdown > 0.0 {
        return;
    }
    *countdown = REFRESH_SECS;
    let Ok(mut text) = texts.single_mut() else {
        return;
    };

    let reading = |value: Option<f64>, format: &dyn Fn(f64) -> String| {
        value.map_or("n/a".to_string(), format)
    };
    let fps = smoothed(&diagnostics, &FrameTimeDiagnosticsPlugin::FPS);
    let frame_ms = smoothed(&diagnostics, &FrameTimeDiagnosticsPlugin::FRAME_TIME);
    let gpu_ms = gpu_frame_millis(&diagnostics);
    #[cfg(not(target_os = "macos"))]
    let process_cpu = smoothed(
        &diagnostics,
        &SystemInformationDiagnosticsPlugin::PROCESS_CPU_USAGE,
    );
    #[cfg(target_os = "macos")]
    let process_cpu = own_usage::cpu_percent(&mut cpu_clock);
    let system_cpu = smoothed(
        &diagnostics,
        &SystemInformationDiagnosticsPlugin::SYSTEM_CPU_USAGE,
    );
    #[cfg(not(target_os = "macos"))]
    let process_memory = smoothed(
        &diagnostics,
        &SystemInformationDiagnosticsPlugin::PROCESS_MEM_USAGE,
    );
    #[cfg(target_os = "macos")]
    let process_memory = own_usage::resident_memory_gib();
    let entities = smoothed(&diagnostics, &EntityCountDiagnosticsPlugin::ENTITY_COUNT);

    text.0 = [
        format!("FPS          {}", reading(fps, &|v| format!("{v:.0}"))),
        format!(
            "Frame        {}",
            reading(frame_ms, &|v| format!("{v:.1} ms"))
        ),
        format!(
            "GPU          {}",
            reading(gpu_ms, &|v| format!("{v:.1} ms"))
        ),
        format!(
            "CPU game     {}",
            reading(process_cpu, &|v| format!("{v:.0} %"))
        ),
        format!(
            "CPU system   {}",
            reading(system_cpu, &|v| format!("{v:.0} %"))
        ),
        format!(
            "Memory       {}",
            reading(process_memory, &|v| format!("{v:.2} GiB"))
        ),
        format!("Entities     {}", reading(entities, &|v| format!("{v:.0}"))),
        format!("Units        {}", units.iter().count()),
    ]
    .join("\n");
}
