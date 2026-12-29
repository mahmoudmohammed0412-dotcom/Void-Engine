mod areas;
mod cube_picture;
mod depth_copy;
mod effects;
mod element_buffer;
mod frame_buffer;
mod gpu_timer;
mod mesh_cache;
mod post;
mod reflection_probe;
#[allow(clippy::module_inception)]
mod render;
mod scene_picture;
mod screen_effect;
mod shadow_map;
mod sync_mode;
mod vertex_array;
mod vertex_buffer;
mod vertex_layout;

use glam::Vec3;

pub(crate) use areas::Areas;
pub(crate) use cube_picture::CubePicture;
pub(crate) use depth_copy::DepthCopy;
pub use effects::Effects;
pub use element_buffer::ElementBuffer;
pub use frame_buffer::FrameBuffer;
pub(crate) use mesh_cache::{LEVELS, MeshCache, level_errors};
pub(crate) use post::{Moment, SunSpot};
pub use reflection_probe::ReflectionProbe;
pub use render::{App, Render};
pub use scene_picture::ScenePicture;
pub use screen_effect::ScreenEffect;
pub(crate) use shadow_map::{CASCADES, ShadowKind, ShadowMap};
pub use sync_mode::SyncMode;
pub use vertex_array::VertexArray;
pub use vertex_buffer::VertexBuffer;
pub use vertex_layout::VertexLayout;

/// How many reflection probes one shader reads. They are the nearest ones.
pub(crate) const PROBES: usize = 4;

/// Fills the whole picture.
pub fn clear_color(color: Vec3) {
    unsafe {
        gl::ClearColor(color.x, color.y, color.z, 1.0);
        gl::Clear(gl::COLOR_BUFFER_BIT);
    }
}

pub fn enable_depth_test() {
    unsafe { gl::Enable(gl::DEPTH_TEST) }
}
