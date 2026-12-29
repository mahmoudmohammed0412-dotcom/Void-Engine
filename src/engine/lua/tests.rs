use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use glam::Vec3;

use crate::EngineContext;
use crate::assets::AssetLibrary;
use crate::component::{Behaviour, Component, ComponentRegistry, ScriptContext, Transform};
use crate::ecs::{EngineObject, Scene};
use crate::input::GamepadState;
use crate::log::{self, Level, Message};
use crate::particle::ParticleSystem;
use crate::physics::{Collider, Collider2D, Rigidbody, Rigidbody2D};
use crate::reflect::FieldValue;
use crate::scripting::*;
use crate::sprite::SpriteRender;
use crate::ui::{RectTransform, UiText};

/// A scene and a folder with script files.
struct Rig {
    scene: Scene,
    ctx: EngineContext,
    folder: PathBuf,
    files: Vec<(PathBuf, String)>,
    prefabs: (ComponentRegistry, AssetLibrary),
    writes: u64,
}

impl Rig {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("lua_test_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let prefabs = write_enemy(&folder);
        Self {
            scene: Scene::for_tests(),
            ctx: EngineContext::for_tests(),
            folder,
            files: Vec::new(),
            prefabs,
            writes: 0,
        }
    }

    /// Saves a file, as Zed does, and lets the engine read it.
    fn write(&mut self, name: &str, code: &str) -> Vec<String> {
        let path = self.folder.join(format!("{name}.lua"));
        std::fs::write(&path, code).unwrap();
        self.writes += 1;
        let time = SystemTime::now() + Duration::from_secs(self.writes);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        let file = (path, format!("Scripts/{name}.lua"));
        if !self.files.contains(&file) {
            self.files.push(file);
        }
        self.ctx.scripts.clone().update_files(&self.files)
    }

    fn object(&mut self, name: &str, scripts: &[&str]) -> EngineObject {
        let object = self.scene.create_engine_object(name);
        for script in scripts {
            let script = FileScript::new(&format!("Scripts/{script}.lua"));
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

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn a_script_moves_its_object() {
    let mut rig = Rig::new("moves");
    rig.write(
        "Mover",
        "speed = 4\nlocal started = 0\n\
         function start() started = started + 1 end\n\
         function update(dt)\n\
           transform.position.x = transform.position.x + speed * dt\n\
           transform.position = transform.position + vec3(0, started, 0)\n\
           transform.scale = transform.scale * 2\n\
         end",
    );
    let object = rig.object("a", &["Mover"]);
    rig.update();
    rig.update();
    assert_eq!(rig.position(object), Vec3::new(4.0, 2.0, 0.0));
    assert_eq!(rig.scene.transform(object).scale, Vec3::splat(4.0));

    // Stop and Play again starts from the file
    rig.scene.set_playing(false);
    rig.update();
    rig.scene.set_playing(true);
    rig.update();
    assert_eq!(rig.position(object).y, 3.0);
}

#[test]
fn fields_show_in_the_order_of_the_file() {
    let mut rig = Rig::new("fields");
    rig.write(
        "Fields",
        "speed = 5\ntitle = 'a'\nlocal hidden = 1\nopen = false\nplace = vec3(1, 2, 3)\n\
         target = Object\nbody = Ref('Rigidbody')\nlist = {}\nfunction update() end",
    );
    let object = rig.object("a", &["Fields"]);
    let script = FileScript::new("Scripts/Fields.lua");
    let fields = rig.ctx.scripts.fields(object, &script);
    let names: Vec<_> = fields.iter().map(|field| field.name.as_str()).collect();
    assert_eq!(names, ["speed", "title", "open", "place", "target", "body"]);
    assert_eq!(fields[0].value, FieldValue::Float(5.0));
    assert_eq!(fields[3].value, FieldValue::Vec3(Vec3::new(1.0, 2.0, 3.0)));
    assert_eq!(fields[4].needed, None);
    assert_eq!(fields[5].needed.as_deref(), Some("Rigidbody"));
}

#[test]
fn chosen_values_reach_the_script() {
    let mut rig = Rig::new("chosen");
    rig.write(
        "Chosen",
        "lives = 3\nspeed = 1.5\ntarget = Object\nbody = Ref('Rigidbody')\nhealth = Ref('Health')\n\
         empty = Object\nresult = ''\n\
         function start()\n\
           result = target.name .. ' ' .. lives .. ' ' .. speed .. ' ' .. tostring(empty)\n\
             .. ' ' .. health.points\n\
           body.mass = 7\n\
         end",
    );
    rig.write("Health", "points = 10");
    let target = rig.object("target", &["Health"]);
    rig.scene.add_component(target, Rigidbody::default());
    let object = rig.object("a", &[]);
    let mut script = FileScript::new("Scripts/Chosen.lua");
    script.fields.insert("lives".into(), FieldValue::Float(9.0));
    script.fields.insert("speed".into(), FieldValue::Float(0.1));
    for name in ["target", "body", "health"] {
        script.fields.insert(name.into(), FieldValue::Object(Some(target)));
    }
    FileScripts::add_to(&mut rig.scene, object, script);
    rig.update();
    assert_eq!(rig.field(object, "result"), FieldValue::Text("target 9 0.1 nil 10".into()));
    assert_eq!(rig.scene.get_component::<Rigidbody>(target).unwrap().mass, 7.0);
    // the inspector still shows the objects while the game runs
    for name in ["target", "body", "health"] {
        assert_eq!(rig.field(object, name), FieldValue::Object(Some(target)), "{name}");
    }
}

#[test]
fn saving_a_file_keeps_the_values_of_a_running_script() {
    let mut rig = Rig::new("reload");
    let code = |speed: &str, step: &str| {
        format!(
            "speed = {speed}\ncount = 0\n\
             function update(dt) count = count + {step} seen = speed end"
        )
    };
    rig.write("Live", &code("1", "1"));
    let object = rig.object("a", &["Live"]);
    rig.update();
    rig.update();
    assert_eq!(rig.write("Live", &code("5", "10")), ["Scripts/Live.lua"]);
    rig.update();
    assert_eq!(rig.field(object, "count"), FieldValue::Float(12.0));
    assert_eq!(rig.field(object, "speed"), FieldValue::Float(5.0));

    // a script that stopped goes on when the mistake is fixed
    rig.write("Live", "speed = 5\ncount = 0\nfunction update(dt) count = count + oops end");
    rig.update();
    assert!(!rig.is_active(object, 0));
    rig.write("Live", &code("5", "10"));
    rig.update();
    assert!(rig.is_active(object, 0));
    assert_eq!(rig.field(object, "count"), FieldValue::Float(22.0));

    // a mistake: the old code goes on
    assert!(rig.write("Live", "function update( oops").is_empty());
    rig.update();
    assert_eq!(rig.field(object, "count"), FieldValue::Float(32.0));
    assert!(rig.is_active(object, 0));
    let errors = rig.messages("near 'oops'");
    let errors = if errors.is_empty() { rig.messages("expected near") } else { errors };
    let place = errors.last().unwrap().place.clone().unwrap();
    assert_eq!((place.file.as_str(), place.line), ("Assets/Scripts/Live.lua", 1));
}

#[test]
fn an_error_stops_only_one_script() {
    let mut rig = Rig::new("errors");
    rig.write("Bad", "function update(dt)\n  local x = missing.value\nend");
    rig.write("Wrong", "function start()\n\n  transform.positoin = vec3(1)\nend");
    rig.write("Good", "n = 0\nfunction update(dt) n = n + 1 end");
    let object = rig.object("errors_object", &["Bad", "Wrong", "Good"]);
    rig.update();
    rig.update();
    assert_eq!([0, 1, 2].map(|index| rig.is_active(object, index)), [false, false, true]);
    assert_eq!(rig.field(object, "n"), FieldValue::Float(2.0));
    let bad = rig.messages("Bad of errors_object stopped");
    assert_eq!((bad.len(), bad[0].level), (1, Level::Error));
    assert_eq!(bad[0].place.as_ref().unwrap().line, 2);
    let wrong = &rig.messages("Wrong of errors_object stopped")[0];
    assert!(wrong.text.contains("no 'positoin'"), "{}", wrong.text);
    assert_eq!(wrong.place.as_ref().unwrap().line, 3);
}

#[test]
fn an_endless_loop_ends() {
    let mut rig = Rig::new("endless");
    rig.write("Endless", "function start() while true do end end");
    let object = rig.object("endless_object", &["Endless"]);
    rig.update();
    assert!(!rig.is_active(object, 0));
    assert!(!rig.messages("endless loop").is_empty());
}

#[test]
fn scripts_find_each_other() {
    let mut rig = Rig::new("others");
    rig.write("Health", "points = 10\nfunction hurt(n) points = points - n end");
    rig.write(
        "Fight",
        "function start()\n\
           object:get('Health').hurt(1)\n\
           scene.find('enemy'):get('Health').hurt(4)\n\
         end",
    );
    let player = rig.object("player", &["Fight", "Health"]);
    let enemy = rig.object("enemy", &["Health"]);
    rig.update();
    assert_eq!(rig.field(player, "points"), FieldValue::Float(9.0));
    assert_eq!(rig.field(enemy, "points"), FieldValue::Float(6.0));
}

#[test]
fn lua_and_rust_scripts_work_together() {
    #[derive(Default, Behaviour)]
    struct Rotator {
        pub speed: Vec3,
    }

    impl Behaviour for Rotator {}

    let mut rig = Rig::new("rust");
    rig.write(
        "Boss",
        "old = 0\nfunction start()\n  local r = object:get('Rotator')\n\
         old = r.speed\n  r.speed = vec3(1, 2, 3)\n  r.speed.y = 5\nend",
    );
    let object = rig.object("a", &["Boss"]);
    rig.scene.add_component(object, Rotator::default());
    let name = Rotator::default().name();
    assert!(has_component(&rig.scene, object, name) && has_component(&rig.scene, object, "Boss"));
    rig.update();
    let speed = rig.scene.get_component::<Rotator>(object).unwrap().speed;
    assert_eq!(speed, Vec3::new(1.0, 5.0, 3.0));
}

#[test]
fn scripts_make_copies_of_prefabs() {
    #[derive(Default, Behaviour)]
    struct Nest;

    impl Behaviour for Nest {
        fn start(&mut self, ctx: &mut ScriptContext) {
            let place = Vec3::new(7.0, 0.0, 0.0);
            assert!(ctx.spawn("Enemy", place).is_some());
            assert!(ctx.spawn("Nobody", place).is_none());
        }
    }

    let mut rig = Rig::new("prefabs");
    rig.write(
        "Hunt",
        "strength = 1\nfunction update()\n  transform.position.y = transform.position.y + 1\nend",
    );
    rig.write(
        "Spawner",
        "function start()\n  local enemy = scene.spawn('Enemy', vec3(1, 2, 3))\n\
         scene.find('Gun').active = false\n  enemy:get('Hunt').strength = 5\n\
         scene.spawn('Prefabs/Enemy.prefab')\n  other = scene.spawn('Nobody')\nend",
    );
    rig.object("prefab_spawner", &["Spawner"]);
    let nest = rig.object("nest", &[]);
    rig.scene.add_component(nest, Nest);
    for _ in 0..3 {
        rig.update();
    }
    let find = |name: &str| rig.scene.find_engine_object(name).unwrap();
    let places = ["Enemy", "Enemy (1)", "Enemy (2)"].map(|name| rig.position(find(name)));
    assert!(!rig.scene.is_active(find("Gun")));
    // the copies run their own scripts
    assert!(places.iter().all(|place| place.y >= 1.0), "{places:?}");
    assert!([1.0, 0.0, 7.0].iter().all(|x| places.iter().any(|place| place.x == *x)));
    assert_eq!(rig.messages("prefab_spawner stopped").len(), 1);
}

#[test]
fn collisions_and_clicks_arrive() {
    let mut rig = Rig::new("collisions");
    rig.write(
        "Touch",
        "hits = 0\nwho = ''\nclicks = 0\n\
         function on_collision_enter(other) hits = hits + 1 who = other.name end\n\
         function on_click() clicks = clicks + 1 end",
    );
    let ground = rig.scene.create_engine_object("ground");
    rig.scene.add_component(ground, Collider::default());
    let ball = rig.object("ball", &["Touch"]);
    rig.scene.transform_mut(ball).position.y = 1.2;
    rig.scene.add_component(ball, Collider::default());
    rig.scene.add_component(ball, Rigidbody::default());
    for _ in 0..60 {
        rig.ctx.time.advance(1.0 / 60.0);
        rig.scene.update(&mut rig.ctx);
    }
    rig.scene.add_click(ball);
    rig.update();
    assert_eq!(rig.field(ball, "hits"), FieldValue::Float(1.0));
    assert_eq!(rig.field(ball, "who"), FieldValue::Text("ground".into()));
    assert_eq!(rig.field(ball, "clicks"), FieldValue::Float(1.0));
}

#[test]
fn scripts_change_the_scene_while_they_run() {
    let mut rig = Rig::new("scene");
    rig.write(
        "Spawner",
        "function start()\n\
           local child = scene.create('child')\n\
           child.parent = object\n\
           child:add('Counter').n = 5\n\
           child:add('Rigidbody').velocity = vec3(0, 3, 0)\n\
           local copy = child:clone('copy')\n\
           copy.transform.position = vec3(1, 2, 3)\n\
           object:add('Counter')\n\
           scene.find('old'):destroy()\n\
           assert(not scene.find('old'))\n\
           assert(#object:children() == 2 and copy.parent == object and copy ~= child)\n\
           local label = scene.create('label')\n\
           label:add('RectTransform').anchor = 'top left'\n\
           label:add('UiText').text = 12\n\
           local layout = label:add('UiLayout')\n\
           layout.kind, layout.columns, layout.align = 'grid', 4, 'space between'\n\
           assert(layout.kind == 'Grid' and layout.align == 'Space Between')\n\
           assert(not label:get('RectTransform').fit)\n\
           camera.position.y = 9\n\
           scene.set_sky('Skies/Night/')\n\
           assert(scene.sky() == 'Skies/Night/')\n\
           scene.set_background(vec3(1, 0, 0))\n\
         end",
    );
    rig.write("Counter", "n = 0\nfunction update(dt) n = n + 1 end");
    let object = rig.object("a", &["Spawner"]);
    rig.object("old", &["Counter"]);
    rig.update();
    rig.update();
    assert!(rig.is_active(object, 0), "{:?}", rig.messages("Spawner of a stopped"));
    let find = |name: &str| rig.scene.find_engine_object(name).unwrap();
    // it is new in the first frame, so it starts in the second one
    assert_eq!(rig.field(find("child"), "n"), FieldValue::Float(6.0));
    assert_eq!(rig.scene.get_component::<FileScripts>(object).unwrap().scripts.len(), 2);
    assert!(rig.scene.get_component::<Rigidbody>(find("copy")).is_some());
    let label = find("label");
    assert_eq!(rig.scene.get_component::<UiText>(label).unwrap().text, "12");
    assert_eq!(rig.scene.get_component::<RectTransform>(label).unwrap().anchor.name(), "Top Left");
    assert_eq!(rig.scene.camera.transform.position.y, 9.0);
}

#[test]
fn scripts_control_particles() {
    let mut rig = Rig::new("particles");
    rig.write(
        "Boom",
        "function start()\n\
           local effect = object:add('ParticleSystem')\n\
           effect:use_preset('explosion')\n\
           assert(not effect.looping and effect.shape == 'Sphere' and effect.is_playing)\n\
           effect.start_color = vec4(0, 1, 0, 1)\n\
           effect.end_color = vec4(0, 0, 1, 0)\n\
           assert(effect.start_color.y == 1 and effect.end_color.z == 1)\n\
           assert(not pcall(function() effect.count = 5 end))\n\
           assert(not pcall(function() effect:use_preset('nothing') end))\n\
           assert(not pcall(function() object.transform:play() end))\n\
           effect.burst = 0\n\
           effect.follow = true\n\
           effect:emit(12)\n\
           effect:stop()\n\
         end",
    );
    let object = rig.object("bomb", &["Boom"]);
    rig.update();
    rig.update();
    assert!(rig.is_active(object, 0), "{:?}", rig.messages("Boom of bomb stopped"));
    let effect = rig.scene.get_component::<ParticleSystem>(object).unwrap();
    assert_eq!((effect.count(), effect.is_playing()), (12, false));
}

#[test]
fn scripts_control_effects() {
    let mut rig = Rig::new("effects");
    rig.write(
        "Boom",
        "function start()\n\
           local player = object:add('EffectPlayer')\n\
           local part = object:add('EffectPart')\n\
           part.length = 3\n\
           player.looping = true\n\
           assert(player.is_playing and player.time == 0 and part.length == 3)\n\
           player:stop()\n\
           assert(not player.is_playing)\n\
           player:play()\n\
           assert(not pcall(function() player.time = 5 end))\n\
           assert(not pcall(function() player:emit(5) end))\n\
         end",
    );
    let object = rig.object("bomb", &["Boom"]);
    rig.update();
    rig.update();
    assert!(rig.is_active(object, 0), "{:?}", rig.messages("Boom of bomb stopped"));
}

#[test]
fn scripts_use_sounds_and_gamepads() {
    let mut rig = Rig::new("sounds");
    rig.write(
        "Player",
        "function start()\n\
           local music = object:add('AudioSource')\n\
           music.sound, music.in_3d, music.far = 'no.wav', true, 9\n\
           assert(music.sound == 'no.wav' and music.far == 9 and music.near == 1)\n\
           music:play()\n\
           assert(music.is_playing and music.time == 0)\n\
           music:pause()\n\
           music:stop()\n\
           assert(not music.is_playing and not pcall(function() music:emit(3) end))\n\
           audio.set_volume(0.5)\n\
           audio.play('no.wav')\n\
           audio.play_at('no.wav', vec3(1, 2, 3), 0.5, 2)\n\
           assert(audio.volume() == 0.5)\n\
           assert(gamepad.count() == 1 and gamepad.name() == 'Test Pad')\n\
           assert(gamepad.is_connected() and not gamepad.is_connected(2))\n\
           assert(gamepad.is_button_down('A') and gamepad.is_button_pressed('a', 1))\n\
           assert(not gamepad.is_button_released('dpad up') and not gamepad.is_button_down('A', 2))\n\
           assert(gamepad.left_stick().x == 1 and gamepad.right_stick() == vec2(0, 0))\n\
           assert(gamepad.left_trigger() == 0 and gamepad.right_trigger() == 1)\n\
           gamepad.set_dead_zone(0.3)\n\
           assert(not gamepad.can_vibrate() and gamepad.vibration() == 1)\n\
           gamepad.set_vibration(0.5)\n\
           assert(network.state() == 'off' and network.id() == 0 and #network.players() == 0)\n\
           assert(network.host(0, 4) and network.is_host() and network.players()[1] == 1)\n\
           network.send('hi') network.send_fast('hi', 2)\n\
           assert(network.receive() == nil and type(network.addresses()) == 'table')\n\
           assert(not pcall(network.send, 'hi', 0))\n\
           network.stop()\n\
           assert(network.state() == 'off')\n\
           gamepad.vibrate(1, 0.5, 60)\n\
           gamepad.vibrate(1, 1, 60, 2)\n\
           gamepad.stop_vibration(2)\n\
           assert(not pcall(gamepad.vibrate, 1, 1, 1, 5))\n\
           assert(scene.selected_button() == nil)\n\
           scene.select_button(object)\n\
           assert(scene.selected_button() == object)\n\
           local button = object:add('UiButton')\n\
           assert(button.navigation)\n\
           button.navigation = false\n\
           assert(not pcall(gamepad.is_button_down, 'Q'))\n\
           assert(not pcall(gamepad.is_connected, 5))\n\
         end",
    );
    let mut state = GamepadState::REST;
    state.buttons[0] = true;
    (state.axes[0], state.axes[5]) = (1.0, 1.0);
    rig.ctx.gamepads.set_for_tests(1, &state);
    let object = rig.object("radio", &["Player"]);
    rig.update();
    rig.update();
    assert!(rig.is_active(object, 0), "{:?}", rig.messages("Player of radio stopped"));
    assert_eq!(rig.ctx.gamepads.dead_zone, 0.3);
    assert_eq!(rig.ctx.gamepads.sent_for_tests(1).to_array(), [0.5, 0.25]);
    assert_eq!(rig.ctx.gamepads.sent_for_tests(2).to_array(), [0.0; 2]);
    assert_eq!(rig.scene.selected_button(), Some(object));
}

#[test]
fn a_script_can_destroy_itself() {
    let mut rig = Rig::new("destroy");
    rig.write("Gone", "function start() object:destroy() end\nfunction update(dt) error('no') end");
    rig.object("gone_object", &["Gone"]);
    rig.update();
    rig.update();
    assert!(rig.scene.find_engine_object("gone_object").is_none());
    assert!(rig.messages("Gone of").is_empty());
}

#[test]
fn vectors_calculate() {
    let mut rig = Rig::new("vectors");
    rig.write(
        "Vectors",
        "done = false\nfunction start()\n\
         local a, b = vec3(1, 2, 3), vec3(2)\n\
         assert(a + b == vec3(3, 4, 5) and a - b == vec3(-1, 0, 1))\n\
         assert(a * 2 == 2 * a and a * b == vec3(2, 4, 6) and a / 2 == vec3(0.5, 1, 1.5))\n\
         assert(-a == vec3(-1, -2, -3) and vec3(3, 4, 0):length() == 5)\n\
         assert(vec3(1, 0, 0):cross(vec3(0, 1, 0)) == vec3(0, 0, 1) and a:dot(b) == 12)\n\
         assert(vec3(0, 0, 9):normalize().z == 1 and vec3():normalize() == vec3())\n\
         assert(tostring(vec4(1, 0.5, 0, 1)) == '(1, 0.5, 0, 1)' and vec4(1).a == 1)\n\
         local copy = a:copy() copy.x = 9 assert(a.x == 1)\n\
         assert(not pcall(function() return vec2(1, 2) + a end))\n\
         assert(not pcall(function() return vec2(1, 2).z end))\n\
         transform:look_at(vec3(5, 0, 0))\n\
         assert(transform.forward:distance(vec3(1, 0, 0)) < 0.001)\n\
         done = true end",
    );
    let object = rig.object("vectors_object", &["Vectors"]);
    rig.update();
    let errors = rig.messages("Vectors of");
    assert_eq!(rig.field(object, "done"), FieldValue::Bool(true), "{errors:?}");
}

#[test]
fn the_inspector_changes_a_running_script() {
    let mut rig = Rig::new("inspector");
    rig.write("Shown", "speed = 1\nseen = 0\nfunction update(dt) seen = speed end");
    let object = rig.object("a", &["Shown"]);
    rig.update();
    let host = rig.ctx.scripts.clone();
    let mut ctx = ScriptContext { object, scene: &mut rig.scene, engine: &mut rig.ctx };
    host.set_field(&mut ctx, "Scripts/Shown.lua", "speed", &FieldValue::Float(2.5));
    rig.update();
    assert_eq!(rig.field(object, "seen"), FieldValue::Float(2.5));
}

#[test]
fn a_missing_file_says_so() {
    let mut rig = Rig::new("missing");
    let object = rig.object("missing_object", &["Nowhere"]);
    assert_eq!(rig.ctx.scripts.state("Scripts/Nowhere.lua"), FileState::Missing);
    rig.update();
    assert!(!rig.is_active(object, 0));
    assert_eq!(rig.messages("Scripts/Nowhere.lua is missing").len(), 1);
    assert!(Path::new(&rig.folder).exists());
}

#[test]
fn the_examples_of_the_guide_work() {
    let guide = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/scripting-lua.md");
    let guide = std::fs::read_to_string(guide).unwrap();
    let mut rig = Rig::new("guide");
    let blocks = guide.split("```lua").skip(1).map(|rest| rest.split("```").next().unwrap());
    let mut objects = Vec::new();
    for (index, code) in blocks.enumerate() {
        // the short ones go inside a function
        let is_script = ["function ", "= Object"].iter().any(|part| code.contains(part));
        let code = if is_script { code.into() } else { format!("function start()\n{code}\nend") };
        let name = format!("Guide{index}");
        assert_eq!(rig.write(&name, &code), [format!("Scripts/{name}.lua")], "{code}");
        let object = rig.object(&format!("guide{index}"), &[&name]);
        rig.scene.add_component(object, Rigidbody::default());
        rig.scene.add_component(object, Collider::default());
        rig.scene.add_component(object, SpriteRender::default());
        rig.scene.add_component(object, UiText::default());
        objects.push(object);
    }
    for _ in 0..3 {
        rig.update();
        for object in &objects {
            rig.scene.add_click(*object);
        }
    }
    for (index, object) in objects.iter().enumerate() {
        let errors = rig.messages(&format!("Guide{index} of"));
        assert!(rig.is_active(*object, 0), "{errors:?}");
    }
    assert!(objects.len() > 12);
}

#[test]
fn scripts_change_the_graphics_settings() {
    let mut rig = Rig::new("graphics");
    let code = "text = \"\"\nfunction start()\n  graphics.quality = \"low\"\n  \
        text = graphics.quality\n  graphics.anti_aliasing = 8\n  graphics.fps_limit = 60\n  \
        graphics.shadows = 4096\n  graphics.card = \"fast\"\n  light.shadow_strength = 0.5\n  \
        effects.glow = 2\n  effects.soft_highlights = false\n  \
        text = text .. graphics.quality\nend";
    rig.write("Options", code);
    let object = rig.object("a", &["Options"]);
    rig.update();
    assert_eq!(rig.field(object, "text"), FieldValue::Text("LowCustom".into()));
    let graphics = &rig.ctx.graphics;
    assert_eq!((graphics.anti_aliasing, graphics.fps_limit), (8, 60));
    assert_eq!(graphics.card, crate::graphics_card::GraphicsCard::Fast);
    assert_eq!((graphics.render_scale, graphics.shadows), (0.75, 4096));
    assert_eq!(rig.scene.light.shadow_strength, 0.5);
    assert_eq!((rig.scene.effects.glow, rig.scene.effects.soft_highlights), (2.0, false));
}

#[test]
fn a_script_plays_with_the_2d_physics() {
    let mut rig = Rig::new("flat");
    rig.write(
        "Jump",
        "who = ''\nbelow = ''\nfunction start()\n\
           local body = object:get('Rigidbody2D')\n\
           body:add_impulse(vec2(0, 2)) body:add_torque(0) body.freeze_rotation = true\n\
           assert(not pcall(body.add_impulse, body, vec3(1, 2, 3)))\n\
           assert(not pcall(body.add_torque, body, vec2(1, 2)))\n\
           local solid = object:get('Collider2D')\n\
           solid.shape = 'circle' solid.radius = 0.5\n\
           physics2d.set_gravity(vec2(0, -20))\n\
           assert(physics2d.gravity().y == -20)\n\
         end\n\
         function on_collision_enter(other)\n\
           who = other.name\n\
           local hit = physics2d.raycast(vec2(0, 5), vec2(0, -1), 20, object)\n\
           below = hit.object.name\n\
         end",
    );
    let ground = rig.scene.create_engine_object("ground");
    rig.scene.add_component(ground, Collider2D::default());
    // a 3D collider at the same place is in another world
    let ghost = rig.scene.create_engine_object("ghost");
    rig.scene.add_component(ghost, Collider::default());
    rig.scene.transform_mut(ghost).position.y = 1.0;
    let ball = rig.object("ball", &["Jump"]);
    rig.scene.transform_mut(ball).position = Vec3::new(0.0, 1.5, 9.0);
    rig.scene.add_component(ball, Collider2D::default());
    rig.scene.add_component(ball, Rigidbody2D::default());
    for _ in 0..90 {
        rig.ctx.time.advance(1.0 / 60.0);
        rig.scene.update(&mut rig.ctx);
    }
    assert!(rig.is_active(ball, 0), "{:?}", rig.messages("Jump of ball stopped"));
    assert_eq!(rig.field(ball, "who"), FieldValue::Text("ground".into()));
    assert_eq!(rig.field(ball, "below"), FieldValue::Text("ground".into()));
    let position = rig.scene.transform(ball).position;
    assert!((position.y - 1.0).abs() < 0.03 && position.z == 9.0, "{position}");
}
