use std::collections::BTreeMap;
use std::sync::LazyLock;

use glam::{Vec2, Vec3, Vec4};
use regex::Regex;

use super::UniformValue;

#[derive(Clone)]
pub struct UniformData {
    pub glsl_type: String,
    pub default_value: Option<UniformValue>,
}

static UNIFORM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\buniform\s+(\w+)\s+(\w+)\s*(?:=\s*([^;]+))?;").expect("valid pattern")
});

/// Finds every `uniform type name = default;` in the shader source.
pub fn parse_uniforms(source: &str) -> BTreeMap<String, UniformData> {
    UNIFORM
        .captures_iter(source)
        .map(|found| {
            let glsl_type = found[1].to_string();
            let default_value =
                found.get(3).and_then(|text| parse_value(&glsl_type, text.as_str()));
            (found[2].to_string(), UniformData { glsl_type, default_value })
        })
        .collect()
}

fn parse_value(glsl_type: &str, text: &str) -> Option<UniformValue> {
    let text = text.trim();
    match glsl_type {
        "float" => parse_float(text).map(UniformValue::Float),
        "int" => text.parse().ok().map(UniformValue::Int),
        "bool" => Some(UniformValue::Bool(text == "true")),
        "vec2" => parse_vec(text).map(|v| UniformValue::Vec2(Vec2::from_array(v))),
        "vec3" => parse_vec(text).map(|v| UniformValue::Vec3(Vec3::from_array(v))),
        "vec4" => parse_vec(text).map(|v| UniformValue::Vec4(Vec4::from_array(v))),
        _ => None,
    }
}

fn parse_float(text: &str) -> Option<f32> {
    text.trim().trim_end_matches(['f', 'F']).parse().ok()
}

fn parse_vec<const N: usize>(text: &str) -> Option<[f32; N]> {
    let inside = text.split_once('(')?.1.rsplit_once(')')?.0;
    let values: Vec<f32> = inside.split(',').map(parse_float).collect::<Option<_>>()?;
    match values[..] {
        // vec3(0.5) fills every part
        [value] => Some([value; N]),
        _ => values.try_into().ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_types_and_defaults() {
        let uniforms = parse_uniforms(
            "uniform mat4 model;\nuniform vec3 color = vec3(1, 0.5,0);\nuniform vec3 gray = vec3(0.2);
             uniform bool hasLight = true;  uniform float power = 2.5; uniform sampler2D tex;",
        );
        assert_eq!(uniforms.len(), 6);
        assert!(uniforms["model"].default_value.is_none());
        assert_eq!(uniforms["tex"].glsl_type, "sampler2D");
        assert!(matches!(uniforms["hasLight"].default_value, Some(UniformValue::Bool(true))));
        assert!(matches!(uniforms["power"].default_value, Some(UniformValue::Float(2.5))));
        let Some(UniformValue::Vec3(color)) = uniforms["color"].default_value else { panic!() };
        assert_eq!(color, Vec3::new(1.0, 0.5, 0.0));
        let Some(UniformValue::Vec3(gray)) = uniforms["gray"].default_value else { panic!() };
        assert_eq!(gray, Vec3::splat(0.2));
    }
}
