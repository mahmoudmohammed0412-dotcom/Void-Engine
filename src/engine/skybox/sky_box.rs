use std::rc::Rc;

use glam::Mat4;

use super::sky_picture::load_sky;
use super::{CubemapTexture, SkyboxMesh};
use crate::shader::Shader;
use crate::{EngineContext, EngineError};

const SHADER: [&str; 2] =
    ["ShadersFiles/SkyboxShader/vertex", "ShadersFiles/SkyboxShader/fragment"];
const FACES: [&str; 6] = [
    "Assets/skybox/right.jpg",
    "Assets/skybox/left.jpg",
    "Assets/skybox/top.jpg",
    "Assets/skybox/bottom.jpg",
    "Assets/skybox/front.jpg",
    "Assets/skybox/back.jpg",
];

pub struct SkyBox {
    shader: Shader,
    cubemap: Option<Rc<CubemapTexture>>,
    /// The sky that was loaded last, also when it failed.
    shown: Option<String>,
    mesh: SkyboxMesh,
}

impl SkyBox {
    /// The folder of the sky that a scene has when it does not choose one.
    pub const DEFAULT: &str = "skybox";

    pub fn new() -> Result<Self, EngineError> {
        let [vertex, fragment] = SHADER;
        let shader = Shader::from_files("skybox", vertex, fragment)?;
        Ok(Self { shader, cubemap: None, shown: None, mesh: SkyboxMesh::default() })
    }

    /// Loads the sky when it is another one than before: a folder with six pictures, or one
    /// picture. Also shares it with every shader, as the `skybox` uniform.
    pub fn show(&mut self, sky: &str, ctx: &mut EngineContext) {
        if self.shown.as_deref() == Some(sky) {
            return;
        }
        self.shown = Some(sky.to_string());
        let name = if sky.is_empty() { Self::DEFAULT } else { sky };
        // the old one stays when it fails
        let sides = match load_sky(name) {
            Ok(sides) => sides,
            Err(e) if self.cubemap.is_some() || sky.is_empty() => return report!(Error, "{e}"),
            Err(e) => {
                report!(Error, "{e}");
                let Ok(sides) = load_sky(Self::DEFAULT) else { return };
                sides
            }
        };
        let cubemap = Rc::new(CubemapTexture::new(&sides));
        ctx.globals.add_global("skybox", cubemap.clone());
        self.cubemap = Some(cubemap);
    }

    /// The files that every game needs to start.
    pub fn files() -> impl Iterator<Item = &'static str> {
        SHADER.into_iter().chain(FACES)
    }

    pub fn render(&self, view: &Mat4, projection: &Mat4) {
        let Some(cubemap) = &self.cubemap else { return };
        unsafe {
            gl::DepthMask(gl::FALSE); // disable writing to depth
            gl::DepthFunc(gl::LEQUAL); // allow skybox to pass depth
        }
        self.shader.bind();
        // the shader itself removes the translation from the view
        self.shader.uniforms().set_mat4("view", view);
        self.shader.uniforms().set_mat4("projection", projection);
        self.shader.uniforms().set_int("skybox", 0);
        cubemap.bind(0);
        self.mesh.render();
        cubemap.unbind();
        unsafe {
            gl::DepthMask(gl::TRUE);
            gl::DepthFunc(gl::LESS);
        }
    }
}
