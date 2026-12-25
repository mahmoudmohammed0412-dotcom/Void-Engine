use std::hash::{Hash, Hasher};
use std::rc::Rc;

use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::color::Color;
use crate::skybox::CubemapTexture;
use crate::texture::Texture;

/// A value a material or a global can send to a shader.
#[derive(Clone)]
pub enum UniformValue {
    Float(f32),
    Int(i32),
    Bool(bool),
    Vec2(Vec2),
    Vec3(Vec3),
    Vec4(Vec4),
    Mat4(Mat4),
    Texture(Rc<Texture>),
    Cubemap(Rc<CubemapTexture>),
}

impl UniformValue {
    /// The zero value of a GLSL type. Samplers have none.
    pub fn default_of(glsl_type: &str) -> Option<Self> {
        Some(match glsl_type {
            "float" => Self::Float(0.0),
            "int" => Self::Int(0),
            "bool" => Self::Bool(false),
            "vec2" => Self::Vec2(Vec2::ZERO),
            "vec3" => Self::Vec3(Vec3::ZERO),
            "vec4" => Self::Vec4(Vec4::ZERO),
            "mat4" => Self::Mat4(Mat4::IDENTITY),
            _ => return None,
        })
    }

    /// Textures are the same only when they are the same `Rc`.
    pub(crate) fn hash_bits(&self, hasher: &mut impl Hasher) {
        let mut hash = |values: &[f32]| values.iter().for_each(|v| v.to_bits().hash(hasher));
        match self {
            Self::Float(v) => hash(&[*v]),
            Self::Vec2(v) => hash(&v.to_array()),
            Self::Vec3(v) => hash(&v.to_array()),
            Self::Vec4(v) => hash(&v.to_array()),
            Self::Mat4(v) => hash(&v.to_cols_array()),
            Self::Int(v) => v.hash(hasher),
            Self::Bool(v) => v.hash(hasher),
            Self::Texture(texture) => Rc::as_ptr(texture).hash(hasher),
            Self::Cubemap(cubemap) => Rc::as_ptr(cubemap).hash(hasher),
        }
    }

    pub fn glsl_type(&self) -> &'static str {
        match self {
            Self::Float(_) => "float",
            Self::Int(_) => "int",
            Self::Bool(_) => "bool",
            Self::Vec2(_) => "vec2",
            Self::Vec3(_) => "vec3",
            Self::Vec4(_) => "vec4",
            Self::Mat4(_) => "mat4",
            Self::Texture(_) => "sampler2D",
            Self::Cubemap(_) => "samplerCube",
        }
    }
}

macro_rules! from_value {
    ($($type:ty => $variant:ident),+ $(,)?) => {
        $(impl From<$type> for UniformValue {
            fn from(value: $type) -> Self {
                Self::$variant(value)
            }
        })+
    };
}

from_value! {
    f32 => Float,
    i32 => Int,
    bool => Bool,
    Vec2 => Vec2,
    Vec3 => Vec3,
    Vec4 => Vec4,
    Mat4 => Mat4,
    Rc<Texture> => Texture,
    Rc<CubemapTexture> => Cubemap,
}

impl From<Color> for UniformValue {
    fn from(color: Color) -> Self {
        Self::Vec4(color.0)
    }
}
