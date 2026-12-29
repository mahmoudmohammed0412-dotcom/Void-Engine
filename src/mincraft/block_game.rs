use std::rc::Rc;

use glam::{IVec3, Mat4, Vec3};

use super::block::{BlockType, BlockWorld};
use super::raycast::{WireFrameRender, cast_ray};
use VOID::camera::{Camera, FPSCamera};
use VOID::core::{KeyCode, MouseCode};
use VOID::render::enable_depth_test;
use VOID::shader::Shader;
use VOID::texture::{Texture, TextureSettings};
use VOID::{EngineContext, EngineError};

/// The part that every block demo shares: camera, block picking and drawing.
pub struct BlockGame {
    camera: FPSCamera,
    shader: Rc<Shader>,
    texture: Texture,
    wireframe: WireFrameRender,
    selected_block: BlockType,
    hit_block: Option<IVec3>,
}

/// A block the player changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockAction {
    pub position: IVec3,
    /// Air when the block was removed.
    pub block: BlockType,
}

impl BlockGame {
    pub fn new(ctx: &mut EngineContext, position: Vec3, far: f32) -> Result<Self, EngineError> {
        let shader = Shader::from_files("min", "ShadersFiles/Mvertex", "ShadersFiles/Mfragment")?;
        let texture =
            Texture::load("Assets/BlocksTexture.png", TextureSettings::pixel_art(), false)?;
        let mut camera = FPSCamera::new(ctx, position, 5.0);
        camera.set_perspective(90.0, 0.1, far);
        enable_depth_test();
        Ok(Self {
            camera,
            shader: ctx.shaders.add_shader(shader),
            texture,
            wireframe: WireFrameRender::new(3.0)?,
            selected_block: BlockType::Stone,
            hit_block: None,
        })
    }

    pub fn camera(&self) -> &FPSCamera {
        &self.camera
    }

    /// Moves the player. Right click removes a block, left click places one.
    pub fn update(
        &mut self,
        ctx: &mut EngineContext,
        world: &mut impl BlockWorld,
    ) -> Vec<BlockAction> {
        self.camera.update(ctx);
        self.handle_block_selection(ctx);

        let mut actions = Vec::new();
        let hit = cast_ray(self.camera.position(), self.camera.front(), world);
        if let Some(hit) = hit
            && !ctx.mouse.is_cursor_visible()
        {
            if ctx.mouse.is_button_pressed(MouseCode::RIGHT) {
                actions.push(BlockAction { position: hit.block, block: BlockType::Air });
            } else if ctx.mouse.is_button_pressed(MouseCode::LEFT)
                && let Some(position) = hit.place
            {
                actions.push(BlockAction { position, block: self.selected_block });
            }
        }
        for action in &actions {
            world.change_block(action.position, action.block);
        }

        // the world may have changed, so look again
        self.hit_block =
            cast_ray(self.camera.position(), self.camera.front(), world).map(|hit| hit.block);
        actions
    }

    pub fn render(&self, world: &impl BlockWorld) {
        let (view, projection) = (self.camera.view_matrix(), self.camera.projection_matrix());
        self.shader.bind();
        let uniforms = self.shader.uniforms();
        uniforms.set_mat4("u_model", &Mat4::IDENTITY);
        uniforms.set_mat4("u_view", &view);
        uniforms.set_mat4("u_projection", &projection);
        uniforms.set_vec3("lightDir", Vec3::new(-0.3, -1.0, -0.5).normalize());
        uniforms.set_vec3("lightColor", Vec3::ONE);
        uniforms.set_vec3("ambientColor", Vec3::splat(0.3));
        uniforms.set_int("u_texture", 0);
        self.texture.bind(0);
        world.render();
        self.texture.unbind();

        if let Some(block) = self.hit_block {
            self.wireframe.render_wire_cube(block.as_vec3(), &view, &projection);
        }
    }

    fn handle_block_selection(&mut self, ctx: &EngineContext) {
        for (key, block) in [
            (KeyCode::One, BlockType::Stone),
            (KeyCode::Two, BlockType::Dirt),
            (KeyCode::Three, BlockType::Grass),
            (KeyCode::Four, BlockType::Wood),
            (KeyCode::Five, BlockType::Leaves),
        ] {
            if ctx.input.is_key_pressed(key) {
                self.selected_block = block;
            }
        }
    }
}
