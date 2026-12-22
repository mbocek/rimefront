// Rime growing over glass, shared by the main menu's window and the frost over a paused or decided battle.

fn scattered(cell: vec2<f32>) -> vec2<f32> {
    let mixed = fract(vec3<f32>(cell.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    let folded = mixed + dot(mixed, mixed.yzx + 33.33);
    return fract((folded.xx + folded.yz) * folded.zy);
}

fn value_noise(at: vec2<f32>) -> f32 {
    let cell = floor(at);
    let within = fract(at);
    let blend = within * within * (3.0 - 2.0 * within);
    return mix(
        mix(scattered(cell).x, scattered(cell + vec2<f32>(1.0, 0.0)).x, blend.x),
        mix(scattered(cell + vec2<f32>(0.0, 1.0)).x, scattered(cell + vec2<f32>(1.0, 1.0)).x, blend.x),
        blend.y,
    );
}

// Needles of ice: ridges of noise stretched along three directions, as rime crystals branch at 60 degrees.
fn ice_needles(at: vec2<f32>) -> f32 {
    let bent = at + 0.35 * vec2<f32>(value_noise(at * 1.7), value_noise(at * 1.7 + 9.2));
    var sharpest = 0.0;
    for (var branch = 0; branch < 3; branch++) {
        let angle = 0.4 + f32(branch) * 1.0472;
        let along = vec2<f32>(cos(angle), sin(angle));
        let across = vec2<f32>(-along.y, along.x);
        let stretched = vec2<f32>(dot(bent, along) * 1.6, dot(bent, across) * 15.0);
        let ridge = 1.0 - abs(2.0 * value_noise(stretched + f32(branch) * 31.7) - 1.0);
        sharpest = max(sharpest, ridge * ridge * ridge);
    }
    return sharpest;
}

// Over 1 deep in the rime and under 0 on clear glass; `square` is the place in parts of the window's height
// and `reach` how far from the edges the rime comes.
fn rime_growth(square: vec2<f32>, aspect: f32, reach: f32, needles: f32) -> f32 {
    let to_edge = min(min(square.x, aspect - square.x), min(square.y, 1.0 - square.y));
    let patches = value_noise(square * 3.0) * 0.6 + value_noise(square * 9.0) * 0.4;
    return 1.0 - to_edge / reach + (patches - 0.5) * 0.7 + (needles - 0.4) * 0.45;
}
