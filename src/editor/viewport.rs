use std::rc::Rc;

use glam::Vec2;
use imgui::{Image, TextureId, Ui};

use VOID::EngineContext;
use VOID::texture::Texture;

/// A picture that fills the rest of a panel. `draw` gets its size in pixels.
/// Returns the corner and the size on the screen, or None when there is no space.
pub(super) fn show_picture(
    ui: &Ui,
    engine: &mut EngineContext,
    draw: impl FnOnce(&mut EngineContext, (u32, u32)) -> Option<Rc<Texture>>,
) -> Option<(Vec2, Vec2)> {
    let size = Vec2::from(ui.content_region_avail()).floor();
    if size.min_element() < 1.0 {
        return None;
    }
    let pixels = size * Vec2::from(ui.io().display_framebuffer_scale);
    let picture = draw(engine, (pixels.x as u32, pixels.y as u32))?;

    let corner = Vec2::from(ui.cursor_screen_pos());
    Image::new(TextureId::new(picture.id() as usize), size.to_array())
        .uv0([0.0, 1.0])
        .uv1([1.0, 0.0])
        .build(ui);
    Some((corner, size))
}
