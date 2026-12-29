use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use glam::Vec3;

use super::Sdk;
use crate::EngineContext;
use crate::assets::AssetLibrary;
use crate::component::{Behaviour, ComponentRegistry, ScriptContext, Transform};
use crate::core::KeyCode;
use crate::ecs::{EngineObject, Scene};
use crate::input::GamepadState;
use crate::log::{self, Level, Message};
use crate::physics::{Collider, Rigidbody};
use crate::reflect::FieldValue;
use crate::scripting::*;
use crate::sprite::SpriteRender;
use crate::ui::{RectTransform, UiText};

/// .NET is only there once in a program, so these tests wait for each other.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// A scene and a folder with script files.
struct Rig {
    scene: Scene,
    ctx: EngineContext,
    sdk: Sdk,
    folder: PathBuf,
    files: Vec<(PathBuf, String)>,
    prefabs: (ComponentRegistry, AssetLibrary),
    _lock: MutexGuard<'static, ()>,
}

impl Rig {
    /// None without the SDK, then the editor works without C# too.
    fn new(name: &str) -> Option<Self> {
        let lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let sdk = Sdk::find().ok()?;
        let folder = target().join(name);
        std::fs::create_dir_all(folder.join("Scripts")).unwrap();
        let (scene, ctx) = (Scene::for_tests(), EngineContext::for_tests());
        let prefabs = write_enemy(&folder);
        Some(Self { scene, ctx, sdk, folder, files: Vec::new(), prefabs, _lock: lock })
    }

    fn try_load(&mut self, scripts: &[(&str, &str)]) -> Result<(), Vec<super::CompileError>> {
        self.files.clear();
        let mut sources = Vec::new();
        for (name, code) in scripts {
            let key = format!("Scripts/{name}.cs");
            std::fs::write(self.folder.join(&key), format!("using VOID;\n{code}")).unwrap();
            sources.push(PathBuf::from(&key));
            self.files.push((self.folder.join(&key), key));
        }
        let host = self.ctx.scripts.clone();
        host.update_files(&self.files);
        let output = target();
        let library = self.sdk.compile(&self.folder, &sources, &output, false)?;
        host.load_library(&library).unwrap();
        Ok(())
    }

    fn load(&mut self, scripts: &[(&str, &str)]) {
        self.try_load(scripts).unwrap();
    }

    fn object(&mut self, name: &str, scripts: &[&str]) -> EngineObject {
        let object = self.scene.create_engine_object(name);
        for script in scripts {
            let script = FileScript::new(&format!("Scripts/{script}.cs"));
            FileScripts::add_to(&mut self.scene, object, script);
        }
        object
    }

    fn update(&mut self) {
        self.ctx.time.advance(0.5);
        let (registry, assets) = &mut self.prefabs;
        run_scene(&mut self.scene, &mut self.ctx, registry, assets);
    }

    fn field(&self, object: EngineObject, name: &str) -> FieldValue {
        let scripts = &self.scene.get_component::<FileScripts>(object).unwrap().scripts;
        let fields = scripts.iter().flat_map(|script| self.ctx.scripts.fields(object, script));
        fields.into_iter().find(|field| field.name == name).unwrap().value
    }

    fn is_active(&self, object: EngineObject, index: usize) -> bool {
        self.scene.get_component::<FileScripts>(object).unwrap().scripts[index].active
    }

    fn position(&self, object: EngineObject) -> Vec3 {
        self.scene.get_component::<Transform>(object).unwrap().position
    }

    /// The messages of this test. The others run at the same time.
    fn messages(&self, part: &str) -> Vec<Message> {
        log::history().into_iter().filter(|message| message.text.contains(part)).collect()
    }
}

fn target() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/csharp_test")
}

/// Leaves the test when C# is not installed.
macro_rules! rig {
    ($name:literal) => {
        match Rig::new($name) {
            Some(rig) => rig,
            None => return,
        }
    };
}

#[test]
fn the_app_gets_the_parts_of_dotnet_that_compile_a_script() {
    let Ok(sdk) = Sdk::find() else { return };
    let files = sdk.files_for_app();
    let has = |end: &str| files.iter().any(|(name, _)| name.ends_with(end));
    assert!(has("dotnet.exe") && has("hostfxr.dll") && has("coreclr.dll"));
    assert!(has("Roslyn/bincore/csc.dll") && has("System.Runtime.dll") && !has("vbc.dll"));
    assert!(files.iter().all(|(name, path)| name.is_relative() && path.is_file()));
}

#[test]
fn a_script_moves_its_object() {
    let mut rig = rig!("moves");
    rig.load(&[(
        "Mover",
        "class Mover : Behaviour {
            public float speed = 4;
            int started;
            void Start() { started++; }
            void Update() {
                transform.position += new Vector3(speed * Time.deltaTime, started, 0);
                transform.scale *= 2;
            }
        }",
    )]);
    let object = rig.object("a", &["Mover"]);
    rig.update();
    rig.update();
    assert_eq!(rig.position(object), Vec3::new(4.0, 2.0, 0.0));
    assert_eq!(rig.scene.transform(object).scale, Vec3::splat(4.0));
}

#[test]
fn fields_are_shown_and_changed() {
    let mut rig = rig!("fields");
    rig.load(&[
        (
            "Fields",
            "public class Fields : Behaviour {
                public float speed = 2.5f; public int lives = 3; public bool on = true;
                public string title; public Vector3 place = Vector3.up;
                public EngineObject target; public Rigidbody body; public Other other;
                [SerializeField] int shown = 7;
                [HideInInspector] public int hidden; int secret; public static int one;
                public System.Action action; public readonly int fixedNumber = 1;
                void Update() { if (other) place.x = other.number; lives++; }
            }",
        ),
        ("Other", "public class Other : Behaviour { public int number = 9; }"),
    ]);
    let object = rig.object("a", &["Fields"]);
    let friend = rig.object("b", &["Other"]);
    let mut script = FileScript::new("Scripts/Fields.cs");
    let fields = rig.ctx.scripts.fields(object, &script);
    let names: Vec<_> = fields.iter().map(|field| field.name.as_str()).collect();
    let wanted = ["speed", "lives", "on", "title", "place", "target", "body", "other", "shown"];
    assert_eq!(names, wanted);
    assert_eq!(fields[1].value, FieldValue::Int(3));
    assert_eq!(fields[3].value, FieldValue::Text(String::new()));
    assert_eq!(fields[6].needed.as_deref(), Some("Rigidbody"));
    assert_eq!(fields[7].needed.as_deref(), Some("Other"));
    assert!(has_component(&rig.scene, friend, "Other"));

    script.fields.insert("lives".into(), FieldValue::Int(10));
    script.fields.insert("other".into(), FieldValue::Object(Some(friend)));
    // the type of the field is another one now
    script.fields.insert("speed".into(), FieldValue::Text("fast".into()));
    rig.scene.get_component_mut::<FileScripts>(object).unwrap().scripts[0] = script;
    rig.update();
    assert_eq!(rig.field(object, "lives"), FieldValue::Int(11));
    assert_eq!(rig.field(object, "speed"), FieldValue::Float(2.5));
    assert_eq!(rig.field(object, "place"), FieldValue::Vec3(Vec3::new(9.0, 1.0, 0.0)));
    assert_eq!(rig.field(object, "other"), FieldValue::Object(Some(friend)));

    let host = rig.ctx.scripts.clone();
    let mut ctx = ScriptContext { object, scene: &mut rig.scene, engine: &mut rig.ctx };
    host.set_field(&mut ctx, "Scripts/Fields.cs", "lives", &FieldValue::Int(50));
    host.set_field(&mut ctx, "Scripts/Fields.cs", "other", &FieldValue::Object(None));
    assert_eq!(rig.field(object, "lives"), FieldValue::Int(50));
    assert_eq!(rig.field(object, "other"), FieldValue::Object(None));
}

#[test]
fn an_error_stops_only_its_script() {
    let mut rig = rig!("errors");
    rig.load(&[
        (
            "Broken",
            "class Broken : Behaviour {
                public EngineObject target;
                void Update() {
                    target.name = \"x\";
                }
            }",
        ),
        (
            "Wrong",
            "class Wrong : Behaviour { void Start() { GetComponent<Transform>().Get(\"size\"); } }",
        ),
        ("Field", "class Field : Behaviour { float now = Time.time; }"),
        ("Fine", "class Fine : Behaviour { public int count; void Update() { count++; } }"),
        ("Helper", "class NoScript {}"),
    ]);
    let object = rig.object("csharp_errors", &["Broken", "Wrong", "Fine", "Helper", "Nowhere"]);
    rig.update();
    rig.update();
    let active: Vec<_> = (0..5).map(|index| rig.is_active(object, index)).collect();
    assert_eq!(active, [false, false, true, false, false]);
    assert_eq!(rig.field(object, "count"), FieldValue::Int(2));

    let messages = rig.messages("of csharp_errors stopped");
    let find = |name: &str| messages.iter().find(|m| m.text.starts_with(name)).unwrap();
    let broken = find("Broken");
    assert!(broken.text.contains("NullReferenceException"), "{}", broken.text);
    let place = broken.place.as_ref().unwrap();
    assert_eq!((place.file.as_str(), place.line), ("Scripts/Broken.cs", 5));
    assert!(find("Wrong").text.contains("Transform has no 'size'"), "{}", find("Wrong").text);
    assert!(find("Helper").text.contains("class Helper : Behaviour"));
    assert!(find("Nowhere").text.contains("missing"));
    assert!(rig.messages("Field can not be used").iter().all(|m| m.level == Level::Error));
    assert!(!rig.messages("Field can not be used").is_empty());
    let state = |name: &str| rig.ctx.scripts.state(name);
    assert_eq!(state("Scripts/Fine.cs"), FileState::Ready);
    assert_eq!(state("Scripts/Field.cs"), FileState::Broken);
    assert_eq!(state("Scripts/Nowhere.cs"), FileState::Missing);
}

#[test]
fn the_compiler_says_where_the_error_is() {
    let mut rig = rig!("compiler");
    let errors = rig.try_load(&[("Bad", "class Bad : Behaviour {\n  int a = \"x\";\n}")]);
    let error = &errors.unwrap_err()[0];
    assert!(error.text.contains("CS0029"), "{}", error.text);
    let place = error.place.as_ref().unwrap();
    assert_eq!((place.file.as_str(), place.line, place.column), ("Scripts/Bad.cs", 3, 11));
}

#[test]
fn new_code_keeps_the_values() {
    let mut rig = rig!("reload");
    let code = |step: i32, power: i32, more: &str| {
        format!(
            "class Live : Behaviour {{
                public int count; public int power = {power}; public Friend friend;
                System.Collections.Generic.List<int> list = new(); int starts; {more}
                void Start() {{ starts++; friend = Scene.Find(\"live_b\").GetComponent<Friend>(); }}
                void Update() {{
                    count += {step}; list.Add(count); friend.seen = list.Count * 10 + starts;
                }}
            }}"
        )
    };
    let friend_code = "class Friend : Behaviour { public int seen; }";
    rig.load(&[("Live", &code(1, 5, "")), ("Friend", friend_code)]);
    let object = rig.object("live_a", &["Live"]);
    let friend = rig.object("live_b", &["Friend"]);
    rig.update();
    rig.update();
    assert_eq!(rig.field(friend, "seen"), FieldValue::Int(21));

    rig.load(&[("Live", &code(100, 6, "public bool isNew = true;")), ("Friend", friend_code)]);
    rig.update();
    assert_eq!(rig.field(object, "count"), FieldValue::Int(102));
    assert_eq!(rig.field(object, "power"), FieldValue::Int(6));
    assert_eq!(rig.field(object, "isNew"), FieldValue::Bool(true));
    assert_eq!(rig.field(friend, "seen"), FieldValue::Int(31));

    // an error switches it off until there is new code
    rig.load(&[("Live", "class Live : Behaviour { public int count; void Update() { throw new System.Exception(\"csharp_live\"); } }"), ("Friend", friend_code)]);
    rig.update();
    assert!(!rig.is_active(object, 0));
    rig.load(&[(
        "Live",
        "class Live : Behaviour { public int count; void Update() { count++; } }",
    )]);
    rig.update();
    assert!(rig.is_active(object, 0));
    assert_eq!(rig.field(object, "count"), FieldValue::Int(103));
    assert_eq!(rig.ctx.scripts.state("Scripts/Friend.cs"), FileState::Missing);

    // Stop and Play begin again
    rig.scene.set_playing(false);
    rig.update();
    rig.scene.set_playing(true);
    rig.update();
    assert_eq!(rig.field(object, "count"), FieldValue::Int(1));
}

#[derive(Default, opengl_macros::Behaviour)]
struct RustPart {
    pub number: i32,
}

impl Behaviour for RustPart {}

#[test]
fn scripts_use_the_whole_engine() {
    let mut rig = rig!("api");
    rig.load(&[
        (
            "Api",
            r#"class Api : Behaviour {
                static void Is(bool right, [System.Runtime.CompilerServices.CallerLineNumber] int line = 0)
                {
                    if (!right) throw new System.Exception("line " + line);
                }
                void Start()
                {
                    EngineObject box = Scene.Find("box");
                    Is(box != null && box.name == "box" && Scene.Find("nobody") == null);
                    box.transform.position = new Vector3(1, 2, 3);
                    Is(box.transform.position == new Vector3(1, 2, 3));
                    box.transform.LookAt(new Vector3(1, 2, -10));
                    Is(Vector3.Distance(box.transform.forward, Vector3.forward) < 0.001f);

                    Rigidbody body = box.AddComponent<Rigidbody>();
                    body.mass = 4; body.useGravity = false; body.AddImpulse(Vector3.up);
                    Is(body && body.mass == 4 && !body.useGravity);
                    Is(box.GetComponent<Rigidbody>() == body && box.GetComponent<Lamp>() == null);
                    Collider collider = box.AddComponent<Collider>();
                    collider.shape = ColliderShape.Sphere; collider.radius = 2;
                    Is(collider.shape == ColliderShape.Sphere && collider.radius == 2);
                    box.RemoveComponent<Rigidbody>();
                    Is(!body && body == null);

                    UiText label = engineObject.GetComponent<UiText>();
                    label.text = "سلام " + 5; label.align = Align.Right;
                    Is(label.text == "سلام 5" && label.align == Align.Right);
                    engineObject.GetComponent<RectTransform>().anchor = Anchor.TopLeft;
                    Is(engineObject.GetComponent<RectTransform>().anchor == Anchor.TopLeft);
                    UiLayout layout = engineObject.AddComponent<UiLayout>();
                    layout.kind = UiLayoutKind.Grid; layout.columns = 4; layout.align = LayoutAlign.SpaceBetween;
                    Is(layout.kind == UiLayoutKind.Grid && layout.columns == 4);
                    Is(layout.align == LayoutAlign.SpaceBetween && layout.crossAlign == CrossAlign.Center);
                    SpriteRender sprite = engineObject.GetComponent<SpriteRender>();
                    Is(sprite.texture == null); sprite.texture = "Textures/a.png"; sprite.layer = 3;
                    sprite.flipX = true; sprite.size = new Vector2(2, 3); sprite.enabled = false;
                    Is(sprite.texture == "Textures/a.png" && sprite.layer == 3 && !sprite.enabled);
                    Lamp lamp = box.AddComponent<Lamp>();
                    lamp.kind = LampKind.Spot; lamp.shadowStrength = 0.5f; lamp.color = new Vector3(1, 0, 0);
                    Is(lamp.kind == LampKind.Spot && lamp.shadowStrength == 0.5f);

                    ParticleSystem effect = Scene.Create("effect").AddComponent<ParticleSystem>();
                    effect.UsePreset(ParticlePreset.Explosion);
                    Is(!effect.looping && effect.shape == EmitShape.Sphere && effect.blend == ParticleBlend.Add);
                    effect.startColor = new Vector4(1, 0, 0, 1); effect.endSize = 3; effect.maxParticles = 9;
                    Is(effect.startColor.x == 1 && effect.endSize == 3 && effect.maxParticles == 9);
                    Is(effect.isPlaying && effect.count == 0);
                    effect.Stop(); Is(!effect.isPlaying); effect.Play(); effect.Emit(5); effect.Clear();
                    Destroy(effect.engineObject);

                    EffectPlayer player = Scene.Create("player").AddComponent<EffectPlayer>();
                    EffectPart part = player.engineObject.AddComponent<EffectPart>();
                    part.start = 0.5f; part.fadeOut = 0.25f; player.loopDelay = 2;
                    Is(part.start == 0.5f && part.length == 1 && part.fadeOut == 0.25f && player.loopDelay == 2);
                    Is(player.isPlaying); player.Stop(); Is(!player.isPlaying); player.Play();
                    Is(player.isPlaying && player.time == 0);
                    Destroy(player.engineObject);

                    AudioSource music = Scene.Create("music").AddComponent<AudioSource>();
                    music.sound = "no.wav"; music.in3D = true; music.far = 9; music.playOnStart = false;
                    Is(music.sound == "no.wav" && music.in3D && music.far == 9 && !music.playOnStart && music.time == 0);
                    music.Play(); Is(music.isPlaying); music.Pause(); music.Stop(); Is(!music.isPlaying);
                    Audio.volume = 0.5f; Audio.Play("no.wav"); Audio.PlayAt("no.wav", new Vector3(1, 2, 3), 0.5f);
                    Is(Audio.volume == 0.5f);
                    Destroy(music.engineObject);
                    Is(Gamepad.count == 1 && Gamepad.IsConnected() && !Gamepad.IsConnected(2) && Gamepad.Name() == "Test Pad");
                    Is(Gamepad.IsButtonDown(GamepadButton.DpadLeft) && Gamepad.IsButtonPressed(GamepadButton.DpadLeft, 1));
                    Is(!Gamepad.IsButtonDown(GamepadButton.A) && !Gamepad.IsButtonReleased(GamepadButton.DpadLeft));
                    Is(Gamepad.LeftStick() == new Vector2(1, 0) && Gamepad.RightStick(2) == Vector2.zero);
                    Is(Gamepad.LeftTrigger() == 0 && Gamepad.RightTrigger() == 1);
                    Gamepad.deadZone = 0.25f; Is(Gamepad.deadZone == 0.25f);
                    Is(!Gamepad.CanVibrate() && Gamepad.vibration == 1);
                    Is(Network.state == "off" && Network.id == 0 && Network.players.Length == 0);
                    Network.Host(0, 4); Is(Network.isHost && Network.players[0] == 1 && Network.addresses != null);
                    Network.Send("hi"); Network.SendFast("hi", 2); Is(!Network.Receive(out var _)); Network.Stop();
                    Is(Network.state == "off");
                    Gamepad.vibration = 0.5f; Gamepad.Vibrate(1, 0.5f, 60); Gamepad.Vibrate(1, 1, 60, 2); Gamepad.StopVibration(2);
                    UiButton pick = Scene.Create("pick").AddComponent<UiButton>();
                    Is(pick.navigation); pick.navigation = false; Is(!pick.navigation);
                    Is(Scene.selectedButton == null); Scene.selectedButton = pick.engineObject;
                    Is(Scene.selectedButton == pick.engineObject); Scene.selectedButton = null; Is(Scene.selectedButton == null);
                    Destroy(pick.engineObject);

                    RustScript rust = box.GetRustScript("RustPart");
                    rust.Set("number", 7);
                    Is((int)rust.Get("number") == 7 && box.GetRustScript("No") == null);

                    EngineObject child = Scene.Create("child");
                    child.parent = box;
                    Is(child.parent == box && box.children.Length == 1 && box.parent == null);
                    child.active = false; Is(!child.active);
                    EngineObject copy = Instantiate(box, new Vector3(9, 9, 9));
                    Is(copy != box && copy.children.Length == 1 && copy.transform.position.x == 9);
                    copy.name = "copy"; Destroy(copy);
                    Is(!copy && copy == null && Scene.Find("copy") == null && copy.ToString() == "a destroyed object");
                    Is(Scene.objects.Length == 3);

                    Camera.fov = 50; Camera.projection = Projection.Orthographic;
                    Is(Camera.fov == 50 && Camera.projection == Projection.Orthographic);
                    SceneLight.intensity = 2; Effects.glow = 1; GlobalLight.intensity = 0.5f; Is(GlobalLight.intensity == 0.5f); Physics.gravity = Vector3.zero;
                    Is(SceneLight.intensity == 2 && Effects.glow == 1 && Physics.gravity == Vector3.zero);
                    Graphics.quality = Quality.Low; Graphics.fpsLimit = 60;
                    Graphics.card = GraphicsCard.PowerSaving; Is(Graphics.card == GraphicsCard.PowerSaving);
                    Is(Graphics.fpsLimit == 60 && !Graphics.vsync | true);
                    Scene.SetBackground(new Vector3(1, 0, 0)); Scene.SetSky();
                    Scene.SetSky("Skies/Night/"); Is(Scene.sky == "Skies/Night/");
                    Is(!Input.IsKeyDown(KeyCode.W) && !Input.IsAnyKeyPressed() && !Mouse.IsButtonDown(MouseCode.Left));
                    Is(Mouse.delta == Vector2.zero && Time.time > 0);
                    Is(!Physics.Raycast(Vector3.zero, Vector3.up, out RaycastHit hit, 5, engineObject));

                    var flat = Scene.Create("flat").AddComponent<Rigidbody2D>();
                    flat.velocity = new Vector2(1, 2); flat.gravityScale = 0; flat.freezeRotation = true;
                    flat.angularVelocity = 3;
                    flat.AddImpulse(Vector2.zero); flat.AddTorque(1);
                    Is(flat.velocity == new Vector2(1, 2) && flat.freezeRotation && flat.angularVelocity == 3);
                    var shape = flat.engineObject.AddComponent<Collider2D>();
                    shape.shape = Collider2DShape.Circle; shape.radius = 2; shape.oneWay = true;
                    Is(shape.shape == Collider2DShape.Circle && shape.radius == 2 && shape.oneWay);
                    Physics2D.gravity = new Vector2(0, -5);
                    Is(Physics2D.gravity == new Vector2(0, -5));
                    Is(!Physics2D.Raycast(Vector2.zero, new Vector2(0, 1), out RaycastHit2D hit2D, 5));
                    Destroy(flat.engineObject);

                    Added added = engineObject.AddComponent<Added>();
                    added.number = 5;
                    Is(engineObject.GetComponent<Added>() == added && GetComponent<Base>() == added);
                    Is(enabled && added.enabled);
                    Scene.Find("box").AddComponent<Added>().number = 6;
                    Is(Scene.Find("box").GetComponent<Added>().number == 6);
                    Debug.Log("csharp_api works"); Debug.LogWarning(null);
                }
            }"#,
        ),
        ("Base", "abstract class Base : Behaviour { public int number; void Update() { number += 10; } }"),
        ("Added", "class Added : Base { }"),
    ]);
    let mut state = GamepadState::REST;
    state.buttons[14] = true;
    (state.axes[0], state.axes[5]) = (1.0, 1.0);
    rig.ctx.gamepads.set_for_tests(1, &state);
    let object = rig.object("me", &["Api"]);
    rig.scene.add_component(object, UiText::default());
    rig.scene.add_component(object, RectTransform::default());
    rig.scene.add_component(object, SpriteRender::default());
    let target = rig.object("box", &[]);
    rig.scene.add_component(target, RustPart::default());
    rig.update();
    assert!(rig.is_active(object, 0), "{:?}", rig.messages("Api of me"));
    assert_eq!(rig.ctx.gamepads.sent_for_tests(1).to_array(), [0.5, 0.25]);
    let log = rig.messages("csharp_api works");
    assert_eq!(log[0].place.as_ref().unwrap().file, "Scripts/Api.cs");
    rig.update();
    let scripts = rig.scene.get_component::<FileScripts>(object).unwrap();
    assert_eq!(scripts.scripts.len(), 2);
    assert_eq!(rig.field(object, "number"), FieldValue::Int(25));
    assert_eq!(rig.scene.get_component::<RustPart>(target).unwrap().number, 7);
    assert!(rig.scene.get_component::<Rigidbody>(target).is_none());
    assert!(rig.scene.get_component::<Collider>(target).is_some());
}

#[test]
fn both_languages_work_on_one_object() {
    let mut rig = rig!("both");
    rig.load(&[(
        "Sharp",
        "class Sharp : Behaviour { void Update() => transform.position += Vector3.right; }",
    )]);
    let lua = rig.folder.join("Scripts/Lua.lua");
    std::fs::write(&lua, "function update() transform.position.y = 7 end").unwrap();
    let mut files = rig.files.clone();
    files.push((lua, "Scripts/Lua.lua".into()));
    let host = rig.ctx.scripts.clone();
    assert_eq!(host.update_files(&files), ["Scripts/Lua.lua"]);
    let object = rig.object("a", &["Sharp"]);
    FileScripts::add_to(&mut rig.scene, object, FileScript::new("Scripts/Lua.lua"));
    rig.update();
    rig.update();
    assert_eq!(rig.position(object), Vec3::new(2.0, 7.0, 0.0));
}

#[test]
fn a_destroyed_object_ends_its_scripts() {
    let mut rig = rig!("destroy");
    rig.load(&[(
        "Gone",
        "class Gone : Behaviour {
            void Start() { Destroy(engineObject); Is(!this); }
            void Is(bool right) { if (!right) throw new System.Exception(); }
            void Update() { Debug.LogError(\"csharp_gone runs\"); }
        }",
    )]);
    let object = rig.object("csharp_gone", &["Gone"]);
    rig.update();
    rig.update();
    assert!(!rig.scene.contains(object));
    assert!(rig.messages("csharp_gone runs").is_empty());
    assert!(rig.messages("Gone stopped").is_empty());
}

#[test]
fn both_sides_have_the_same_lists() {
    let numbers = |code: &str, start: &str| -> Vec<String> {
        let (_, rest) = code.split_once(start).unwrap();
        let (list, _) = rest.split_once('{').unwrap().1.split_once('}').unwrap();
        let words = list.split([',', '\n']).map(str::trim).filter(|word| !word.is_empty());
        words.map(str::to_string).collect()
    };
    let functions: Vec<_> =
        super::bridge::Function::ALL.iter().map(|function| format!("{function:?}")).collect();
    assert_eq!(numbers(include_str!("library/Engine.cs"), "enum Function"), functions);
    let keys: Vec<_> =
        KeyCode::ALL.into_iter().map(|key| format!("{key:?} = {}", key as i32)).collect();
    assert_eq!(numbers(include_str!("library/KeyCode.cs"), "enum KeyCode"), keys);
}

#[test]
fn a_game_gets_only_what_it_needs() {
    let mut rig = rig!("pack");
    rig.load(&[("Small", "class Small : Behaviour { }")]);
    let output = target();
    let library = rig.sdk.compiled(&output).unwrap();
    let files = super::pack(&rig.sdk, &library, &output, &["Scripts/Small.cs".into()]).unwrap();
    let has = |name: &str| files.iter().any(|(other, _)| other == name);
    for name in ["scripts.txt", "Scripts.dll", "Scripts.pdb", "VOID.dll", "runtime/coreclr.dll"] {
        assert!(has(&format!("CSharp/{name}")), "{name} in {files:?}");
    }
    assert!(has("CSharp/runtime/System.Runtime.dll") && !has("CSharp/runtime/System.Net.Http.dll"));
    assert!(files.iter().all(|(_, path)| path.is_file()));
    let size: u64 = files.iter().map(|(_, path)| path.metadata().unwrap().len()).sum();
    assert!(size < 45_000_000, "{size}");
}

#[test]
fn scripts_make_copies_of_prefabs() {
    let mut rig = rig!("prefabs");
    rig.load(&[(
        "Spawner",
        "class Spawner : Behaviour {
            void Start() {
                var enemy = Scene.Spawn(\"Enemy\", new Vector3(1, 2, 3));
                enemy.name = \"First\";
                Instantiate(\"Prefabs/Enemy.prefab\");
                Scene.Spawn(\"Nobody\");
            }
        }",
    )]);
    rig.object("csharp_spawner", &["Spawner"]);
    rig.update();
    let find = |name: &str| rig.scene.find_engine_object(name).unwrap();
    assert_eq!(rig.position(find("First")), Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(rig.position(find("Enemy")), Vec3::ZERO);
    assert_eq!(rig.messages("csharp_spawner stopped").len(), 1);
}

/// The examples of the guide. One without a class is put into the `Start` of its own.
#[test]
fn the_examples_of_the_guide_compile() {
    let mut rig = rig!("guide");
    let guide = include_str!("../../../docs/scripting-csharp.md").replace("\r\n", "\n");
    let blocks: Vec<_> = guide.split("```csharp\n").skip(1).collect();
    assert!(blocks.len() > 12);
    let mut scripts = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        let code = block.split("```").next().unwrap();
        let class = code.split_once("public class ").and_then(|(_, rest)| rest.split_once(" :"));
        scripts.push(match class {
            Some((name, _)) => (name.to_string(), code.to_string()),
            None => {
                let name = format!("Example{index}");
                let class = format!("class {name} : Behaviour {{ void Start() {{\n{code}\n}} }}");
                (name, class)
            }
        });
    }
    let scripts: Vec<_> = scripts.iter().map(|(name, code)| (&name[..], &code[..])).collect();
    rig.load(&scripts);
    for (name, _) in &scripts {
        let key = format!("Scripts/{name}.cs");
        assert_eq!(rig.ctx.scripts.state(&key), FileState::Ready, "{name}");
    }

    // these work without anything else in the scene
    let names: Vec<_> = scripts.iter().map(|(name, _)| *name).collect();
    let object = rig.object("csharp_guide", &names);
    rig.scene.add_component(
        object,
        crate::component::Mesh::from_primitive(crate::geometry::Primitive::Cube),
    );
    rig.scene.add_component(object, Rigidbody::default());
    rig.update();
    let failed = rig.messages("of csharp_guide stopped");
    // a test has no shaders and no Material
    let expected = |message: &Message| {
        let known = ["NullReferenceException", "Shader with name Stander not found"];
        known.iter().any(|text| message.text.contains(text))
    };
    assert!(failed.iter().all(expected), "{failed:?}");
}
