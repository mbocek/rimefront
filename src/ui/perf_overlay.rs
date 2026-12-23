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
#[cfg(not(target_os = "macos"))]
const RENDER_ROOT: &str = "render";
#[cfg(not(target_os = "macos"))]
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
#[cfg(not(target_os = "macos"))]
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

/// Stands in for the GPU time of a frame, which `gpu_settings` in `src/main.rs` turns off on macOS.
#[cfg(target_os = "macos")]
mod gpu_load {
    use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString, CFType};
    use objc2_io_kit::{
        IOIteratorNext, IOObjectRelease, IORegistryEntryCreateCFProperty,
        IOServiceGetMatchingServices, IOServiceMatching, io_registry_entry_t,
    };

    const DEFAULT_MAIN_PORT: libc::mach_port_t = 0;

    /// How busy the whole system keeps its busiest GPU; Apple does not document the figure, so it may be
    /// missing.
    pub fn system_percent() -> Option<f64> {
        let mut graphics_cards = 0;
        // SAFETY: the class name is a C string and the iterator is a valid place to write to.
        let status = unsafe {
            let matching = IOServiceMatching(c"IOAccelerator".as_ptr())?;
            IOServiceGetMatchingServices(
                DEFAULT_MAIN_PORT,
                Some(CFRetained::cast_unchecked(matching)),
                &mut graphics_cards,
            )
        };
        if status != libc::KERN_SUCCESS {
            return None;
        }
        let mut busiest: Option<i64> = None;
        loop {
            let card = IOIteratorNext(graphics_cards);
            if card == 0 {
                break;
            }
            busiest = busiest.max(card_percent(card));
            IOObjectRelease(card);
        }
        IOObjectRelease(graphics_cards);
        busiest.map(|percent| percent as f64)
    }

    fn card_percent(card: io_registry_entry_t) -> Option<i64> {
        let key = CFString::from_static_str("PerformanceStatistics");
        // SAFETY: `card` is a live registry entry; property lists have string keys.
        let statistics = unsafe {
            let property = IORegistryEntryCreateCFProperty(card, Some(&key), None, 0)?;
            let dictionary = property.downcast::<CFDictionary>().ok()?;
            CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(dictionary)
        };
        statistics
            .get(&CFString::from_static_str("Device Utilization %"))?
            .downcast_ref::<CFNumber>()?
            .as_i64()
    }

    #[test]
    fn the_load_is_a_percentage_where_the_system_tells_it() {
        if let Some(percent) = system_percent() {
            assert!((0.0..=100.0).contains(&percent), "{percent}");
        }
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
    #[cfg(not(target_os = "macos"))]
    let gpu = format!(
        "GPU          {}",
        reading(gpu_frame_millis(&diagnostics), &|v| format!("{v:.1} ms"))
    );
    #[cfg(target_os = "macos")]
    let gpu = format!(
        "GPU system   {}",
        reading(gpu_load::system_percent(), &|v| format!("{v:.0} %"))
    );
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
        gpu,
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
