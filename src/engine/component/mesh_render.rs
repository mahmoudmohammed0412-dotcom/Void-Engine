use super::Component;

/// Draws the Mesh of its object with the Material of its object.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshRender {
    pub cast_shadows: bool,
}

impl Default for MeshRender {
    fn default() -> Self {
        Self { cast_shadows: true }
    }
}

impl Component for MeshRender {}
