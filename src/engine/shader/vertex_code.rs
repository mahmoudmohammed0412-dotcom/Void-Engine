//! What the engine must know about the code of a shader to draw it.

use std::sync::LazyLock;

use regex::Regex;

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid pattern")
}

static COMMENT: LazyLock<Regex> = LazyLock::new(|| regex(r"(?s)//[^\n]*|/\*.*?\*/"));
static MODEL: LazyLock<Regex> = LazyLock::new(|| regex(r"\buniform\s+mat4\s+model\s*;"));
static ANY_MODEL: LazyLock<Regex> = LazyLock::new(|| regex(r"\buniform\b[^;]*\bmodel\b"));
static TAKEN: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\bgl_InstanceID\b|\blocation\s*=\s*1[2-5]\b"));
static POSITION: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\blocation\s*=\s*0\s*\)\s*in\s+vec3\s+(\w+)\s*;"));
static OUTPUT: LazyLock<Regex> = LazyLock::new(|| regex(r"\bgl_Position\b([^;]*);"));

static SHADOW: LazyLock<Regex> = LazyLock::new(|| regex(r"\bfloat\s+lightShadow\s*\([^)]*\)\s*;"));
static LAMP: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\bvec3\s+lamp(Light|Shine)\s*\([^)]*\)\s*;"));
static REFLECTION: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\bvec3\s+worldReflection\s*\([^)]*\)\s*;"));
static DISCARD: LazyLock<Regex> = LazyLock::new(|| regex(r"\bdiscard\b"));

/// The same code with one `model` for each object of a group instead of one for all.
/// None when the shader uses it in a way that does not allow this.
pub(super) fn instanced(vertex: &str, fragment: &str) -> Option<String> {
    let code = COMMENT.replace_all(vertex, "");
    let allowed = MODEL.find_iter(&code).count() == 1
        && MODEL.find_iter(vertex).count() == 1
        && !TAKEN.is_match(&code)
        && !ANY_MODEL.is_match(&COMMENT.replace_all(fragment, ""));
    let model = "layout(location = 12) in mat4 model;";
    allowed.then(|| MODEL.replace(vertex, model).into_owned())
}

/// True when the fragment code asks for `lightShadow`, but does not have its own.
pub(super) fn wants_shadows(fragment: &str) -> bool {
    SHADOW.is_match(&COMMENT.replace_all(fragment, ""))
}

/// True when the fragment code asks for `lampLight` or `lampShine`, but does not have its own.
pub(super) fn wants_lamps(fragment: &str) -> bool {
    LAMP.is_match(&COMMENT.replace_all(fragment, ""))
}

/// True when the fragment code asks for `worldReflection`, but does not have its own.
pub(super) fn wants_reflections(fragment: &str) -> bool {
    REFLECTION.is_match(&COMMENT.replace_all(fragment, ""))
}

/// True when some pixels of a triangle can be missing.
pub(super) fn has_holes(fragment: &str) -> bool {
    DISCARD.is_match(&COMMENT.replace_all(fragment, ""))
}

/// True when the code certainly leaves every vertex where the mesh and the object put it.
/// Waves and things that turn to the camera can be outside the box of their mesh.
pub(super) fn keeps_shape(vertex: &str) -> bool {
    let code = COMMENT.replace_all(vertex, "");
    let Some(position) = POSITION.captures(&code).map(|found| found[1].to_string()) else {
        return false;
    };
    let mut outputs = OUTPUT.captures_iter(&code);
    let (Some(output), None) = (outputs.next(), outputs.next()) else { return false };
    let compact = |text: &str| text.split_whitespace().collect::<String>();

    let world = format!("model*vec4({position},1.0)");
    let output = compact(&output[1]);
    let Some(value) = output.strip_prefix("=projection*view*") else { return false };
    if value == world {
        return true;
    }
    // the place in the world has a name, so it must be set once and never changed
    let name = value.strip_prefix("vec4(").and_then(|v| v.strip_suffix(",1.0)")).unwrap_or(value);
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return false;
    }
    let changes = regex(&format!(r"\b{name}\b\s*(?:\.\s*\w+|\[[^\]]*\])?\s*([-+*/]?=)([^;]*);"));
    let mut changes = changes.captures_iter(&code);
    let (Some(change), None) = (changes.next(), changes.next()) else { return false };
    // a function can change it too, when it is an `out` of that function
    let uses = regex(&format!(r"\b{name}\b")).find_iter(&code).count();
    let declared = regex(&format!(r"\bvec[34]\s+{name}\s*;")).find_iter(&code).count();
    let set = compact(&change[2]);
    &change[1] == "="
        && uses == declared + 2
        && [format!("vec3({world})"), format!("({world}).xyz"), world].contains(&set)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vertex_of(file: &str) -> String {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
        let source = std::fs::read_to_string(format!("{folder}{file}")).unwrap();
        source.split("#fragment").next().unwrap().to_string()
    }

    #[test]
    fn knows_which_shaders_move_their_vertices() {
        for (file, keeps) in [
            ("ShadersFiles/StanderVertex", true),
            ("ShadersFiles/StanderShader", true),
            ("ShadersFiles/LitShader", true),
            ("ShadersFiles/ReflectShader", true),
            ("ShadersFiles/funtest/wavVertex", false),
            ("Assets/Shaders/Lighting.shader", true),
            ("Assets/Shaders/Water.shader", false),
            ("Assets/Shaders/Lightning.shader", false),
        ] {
            let vertex = vertex_of(file);
            assert_eq!(keeps_shape(&vertex), keeps, "{file}");
            assert!(instanced(&vertex, "").is_some(), "{file}");
        }
        assert!(keeps_shape(crate::shader::TEMPLATE.split("#fragment").next().unwrap()));
    }

    #[test]
    fn is_careful_with_unknown_code() {
        let start = "layout(location = 0) in vec3 aPos;\nuniform mat4 model;\nvoid main() {";
        let keeps = |code: &str| keeps_shape(&format!("{start}{code}}}"));
        assert!(keeps("vec4 p = model * vec4(aPos, 1.0); gl_Position = projection * view * p;"));
        assert!(!keeps(
            "vec4 p = model * vec4(aPos, 1.0); bend(p); gl_Position = projection * view * p;"
        ));
        assert!(!keeps(
            "vec4 p = model * vec4(aPos, 1.0); p.y += 1.0; gl_Position = projection * view * p;"
        ));
        assert!(!keeps("gl_Position = vec4(aPos, 1.0);"));
        assert!(!keeps(
            "gl_Position = projection * view * model * vec4(aPos, 1.0); gl_Position.x += 1.0;"
        ));
    }

    #[test]
    fn a_shader_asks_for_shadows_with_one_line() {
        assert!(wants_shadows("float lightShadow(vec3 position, vec3 normal);"));
        assert!(wants_shadows("float lightShadow( vec3, vec3 ) ;\nvoid main() {}"));
        assert!(!wants_shadows("// float lightShadow(vec3 position, vec3 normal);"));
        assert!(!wants_shadows("float lightShadow(vec3 p, vec3 n) { return 1.0; }"));
        assert!(wants_lamps("vec3 lampLight(vec3 position, vec3 normal);"));
        assert!(wants_lamps("vec3 lampShine(vec3 p, vec3 n, vec3 toEye, float sharpness);"));
        assert!(!wants_lamps("// vec3 lampLight(vec3 position, vec3 normal);"));
        let asks = "vec3 worldReflection(vec3 position, vec3 direction, float roughness);";
        assert!(wants_reflections(asks) && !wants_reflections(&format!("// {asks}")));
        assert!(has_holes("if (a < 0.5) discard;") && !has_holes("// discard"));
    }

    #[test]
    fn the_fragment_code_can_need_the_model() {
        let vertex = "uniform mat4 model;";
        assert!(instanced(vertex, "uniform vec3 color; // uniform mat4 model;").is_some());
        assert!(instanced(vertex, "uniform mat4 model;").is_none());
        assert!(instanced("int i = gl_InstanceID; uniform mat4 model;", "").is_none());
    }
}
