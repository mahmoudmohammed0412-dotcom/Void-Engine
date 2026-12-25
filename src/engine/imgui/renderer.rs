use std::mem::size_of;

use glam::camera::rh::proj::opengl;
use imgui::{Context, DrawCmd, DrawCmdParams, DrawData, DrawIdx, TextureId};

use crate::EngineError;
use crate::render::{ElementBuffer, VertexArray, VertexBuffer, VertexLayout};
use crate::shader::Shader;
use crate::texture::{FilterMode, Texture, TextureSettings, WrapMode};

const VERTEX: &str = "#version 330 core
layout(location = 0) in vec2 aPos;
layout(location = 1) in vec2 aTex;
layout(location = 2) in vec4 aColor;
uniform mat4 projection;
out vec2 texCoord;
out vec4 vertColor;
void main()
{
    texCoord = aTex;
    vertColor = aColor;
    gl_Position = projection * vec4(aPos, 0.0, 1.0);
}";

const FRAGMENT: &str = "#version 330 core
in vec2 texCoord;
in vec4 vertColor;
uniform sampler2D tex;
out vec4 FragColor;
void main()
{
    FragColor = vertColor * texture(tex, texCoord);
}";

/// Draws the ImGui windows with OpenGL.
pub(crate) struct ImGuiRenderer {
    shader: Shader,
    vao: VertexArray,
    vbo: VertexBuffer,
    ebo: ElementBuffer,
    /// None before `load_fonts`.
    font: Option<Texture>,
}

impl ImGuiRenderer {
    pub fn new() -> Result<Self, EngineError> {
        let shader = Shader::from_source("imgui", VERTEX, FRAGMENT)?;
        let vao = VertexArray::default();
        let vbo = VertexBuffer::default();
        let mut layout = VertexLayout::floats(&[2, 2]);
        layout.push_byte(4);
        vao.add_buffer(&vbo, &layout, 0);
        let ebo = ElementBuffer::default();
        ebo.bind();
        vao.unbind();

        Ok(Self { shader, vao, vbo, ebo, font: None })
    }

    /// The picture with all letters. Again when the fonts change.
    pub fn load_fonts(&mut self, context: &mut Context) {
        let fonts = context.fonts();
        let atlas = fonts.build_rgba32_texture();
        let settings = TextureSettings {
            filter: FilterMode::Linear,
            wrap: WrapMode::Clamp,
            generate_mipmap: false,
            ..Default::default()
        };
        let font = Texture::from_rgba(atlas.data, atlas.width, atlas.height, settings);
        fonts.tex_id = TextureId::new(font.id() as usize);
        self.font = Some(font);
    }

    pub fn render(&self, data: &DrawData, (width, height): (u32, u32)) {
        // imgui-rs reads a null pointer when there is nothing to draw
        if data.draw_lists_count() == 0 {
            return;
        }
        let depth_test = unsafe { gl::IsEnabled(gl::DEPTH_TEST) };
        unsafe {
            gl::Viewport(0, 0, width as i32, height as i32);
            gl::Enable(gl::BLEND);
            gl::BlendFuncSeparate(
                gl::SRC_ALPHA,
                gl::ONE_MINUS_SRC_ALPHA,
                gl::ONE,
                gl::ONE_MINUS_SRC_ALPHA,
            );
            gl::Disable(gl::DEPTH_TEST);
            gl::Enable(gl::SCISSOR_TEST);
            gl::ActiveTexture(gl::TEXTURE0);
        }

        let [left, top] = data.display_pos;
        let [display_width, display_height] = data.display_size;
        let projection =
            opengl::orthographic(left, left + display_width, top + display_height, top, -1.0, 1.0);
        self.shader.bind();
        self.shader.uniforms().set_mat4("projection", &projection);
        self.shader.uniforms().set_int("tex", 0);
        self.vao.bind();

        for list in data.draw_lists() {
            self.vbo.upload(list.vtx_buffer(), gl::STREAM_DRAW);
            self.ebo.upload(list.idx_buffer(), gl::STREAM_DRAW);
            for command in list.commands() {
                if let DrawCmd::Elements { count, cmd_params } = command {
                    draw(count, &cmd_params, data, height);
                }
            }
        }

        self.vao.unbind();
        unsafe {
            gl::Disable(gl::SCISSOR_TEST);
            gl::Disable(gl::BLEND);
            gl::BindTexture(gl::TEXTURE_2D, 0);
            if depth_test == gl::TRUE {
                gl::Enable(gl::DEPTH_TEST);
            }
        }
    }
}

fn draw(count: usize, params: &DrawCmdParams, data: &DrawData, height: u32) {
    let [left, top] = data.display_pos;
    let [scale_x, scale_y] = data.framebuffer_scale;
    let [x1, y1, x2, y2] = params.clip_rect;
    let (x1, x2) = ((x1 - left) * scale_x, (x2 - left) * scale_x);
    let (y1, y2) = ((y1 - top) * scale_y, (y2 - top) * scale_y);
    if x2 <= x1 || y2 <= y1 {
        return;
    }

    let index_type = if size_of::<DrawIdx>() == 2 { gl::UNSIGNED_SHORT } else { gl::UNSIGNED_INT };
    let offset = params.idx_offset * size_of::<DrawIdx>();
    unsafe {
        gl::BindTexture(gl::TEXTURE_2D, params.texture_id.id() as u32);
        gl::Scissor(x1 as i32, (height as f32 - y2) as i32, (x2 - x1) as i32, (y2 - y1) as i32);
        gl::DrawElements(gl::TRIANGLES, count as i32, index_type, offset as *const _);
    }
}
