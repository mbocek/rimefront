use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// Dims the battle under it and lets rime grow from the edges, drawn by assets/shaders/frost.wesl.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Frost {
    /// The colour of the rime; its alpha is how thick it is.
    #[uniform(0)]
    edge: LinearRgba,
    /// 1 for ice crystals, 0 for a smooth glow.
    #[uniform(0)]
    crystals: f32,
}

impl UiMaterial for Frost {
    fn fragment_shader() -> ShaderRef {
        "shaders/frost.wesl".into()
    }
}

/// The looks of the frost, made once.
#[derive(Resource)]
pub struct FrostLooks {
    pub paused: Handle<Frost>,
    pub victory: Handle<Frost>,
    pub defeat: Handle<Frost>,
}

impl FromWorld for FrostLooks {
    fn from_world(world: &mut World) -> Self {
        let mut frosts = world.resource_mut::<Assets<Frost>>();
        let mut look = |edge, crystals| frosts.add(Frost { edge, crystals });
        Self {
            paused: look(LinearRgba::new(0.50, 0.64, 0.80, 0.3), 1.0),
            victory: look(LinearRgba::new(0.90, 0.45, 0.08, 0.22), 0.0),
            defeat: look(LinearRgba::new(0.42, 0.62, 0.90, 0.6), 1.0),
        }
    }
}
