use std::fmt;
use std::path::PathBuf;

/// Everything that can go wrong while loading or setting up.
/// Callers log it and carry on when they can.
#[derive(Debug)]
pub enum EngineError {
    Window(String),
    File { path: PathBuf, source: std::io::Error },
    Image { path: PathBuf, reason: String },
    Model { path: PathBuf, reason: String },
    Scene { path: PathBuf, reason: String },
    ShaderFormat { path: PathBuf, reason: &'static str },
    ShaderCompile { name: String, stage: &'static str, log: String },
    ShaderLink { name: String, log: String },
    FrameBuffer(u32),
    Network(std::io::Error),
    Scripts(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Window(reason) => write!(f, "[Window] {reason}"),
            Self::File { path, source } => write!(f, "[File] {}: {source}", path.display()),
            Self::Image { path, reason } => {
                write!(f, "[Texture] failed to load {}: {reason}", path.display())
            }
            Self::Model { path, reason } => {
                write!(f, "[Model] failed to load {}: {reason}", path.display())
            }
            Self::Scene { path, reason } => write!(f, "[Scene] {}: {reason}", path.display()),
            Self::ShaderFormat { path, reason } => {
                write!(f, "[Shader] {}: {reason}", path.display())
            }
            Self::ShaderCompile { name, stage, log } => {
                write!(f, "[Shader] {name}: failed to compile {stage} shader\n{log}")
            }
            Self::ShaderLink { name, log } => write!(f, "[Shader] {name}: failed to link\n{log}"),
            Self::FrameBuffer(status) => write!(f, "[FrameBuffer] not complete (0x{status:X})"),
            Self::Network(source) => write!(f, "[Network] {source}"),
            Self::Scripts(reason) => write!(f, "[Scripts] {reason}"),
        }
    }
}

impl std::error::Error for EngineError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::File { source, .. } | Self::Network(source) => Some(source),
            _ => None,
        }
    }
}

impl From<std::io::Error> for EngineError {
    fn from(source: std::io::Error) -> Self {
        Self::Network(source)
    }
}
