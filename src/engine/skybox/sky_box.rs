use std::rc::Rc;

use glam::Mat4;

use super::{CubemapTexture, SkyboxMesh};
use crate::shader::Shader;
use crate::{EngineContext, EngineError};

const SHADER: [&str; 2] =
    ["ShadersFiles/SkyboxShader/vertex", "ShadersFiles/SkyboxShader/fragment"];
const FACES: [&str; 6] = [
    "Assits/skybox/right.jpg",
    "Assits/skybox/left.jpg",
    "Assits/skybox/top.jpg",
    "Assits/skybox/bottom.jpg",
    "Assits/skybox/front.jpg",
    "Assits/skybox/back.jpg",
];

pub struct SkyBox {
    shader: Shader,
    cubemap: Rc<CubemapTexture>,
    mesh: SkyboxMesh,
}

impl SkyBox {
    /// Also shares the cubemap with every shader, as the `skybox` uniform.
    pub fn new(ctx: &mut EngineContext) -> Result<Self, EngineError> {
        let [vertex, fragment] = SHADER;
        let shader = Shader::from_files("skybox", vertex, fragment)?;
        let cubemap = Rc::new(CubemapTexture::load(FACES)?);
        ctx.globals.add_global("skybox", cubemap.clone());
        Ok(Self { shader, cubemap, mesh: SkyboxMesh::default() })
    }

    /// The files that every game needs to start.
    pub fn files() -> impl Iterator<Item = &'static str> {
        SHADER.into_iter().chain(FACES)
    }

    pub fn render(&self, view: &Mat4, projection: &Mat4) {
        unsafe {
            gl::DepthMask(gl::FALSE); // disable writing to depth
            gl::DepthFunc(gl::LEQUAL); // allow skybox to pass depth
        }
        self.shader.bind();
        // the shader itself removes the translation from the view
        self.shader.uniforms().set_mat4("view", view);
        self.shader.uniforms().set_mat4("projection", projection);
        self.shader.uniforms().set_int("skybox", 0);
        self.cubemap.bind(0);
        self.mesh.render();
        self.cubemap.unbind();
        unsafe {
            gl::DepthMask(gl::TRUE);
            gl::DepthFunc(gl::LESS);
        }
    }
}
