# Void Engine scripting guide

Everything your Rust scripts can use. There are other languages too, see the
[Lua guide](scripting-lua.md), the easiest one, and the [C# guide](scripting-csharp.md), which is
like Unity.

- [A first script](#a-first-script)
- [When your functions run](#when-your-functions-run)
- [Fields in the Inspector](#fields-in-the-inspector)
- [Pointing to other objects and scripts](#pointing-to-other-objects-and-scripts)
- [The script context: `ctx`](#the-script-context-ctx)
- [Transform: move, turn, scale](#transform-move-turn-scale)
- [Time](#time)
- [Keyboard and mouse](#keyboard-and-mouse)
- [Objects and components](#objects-and-components)
- [Parents and children](#parents-and-children)
- [Physics](#physics)
- [Meshes and materials](#meshes-and-materials)
- [Sprites and 2D](#sprites-and-2d)
- [Camera and light](#camera-and-light)
- [Particles](#particles)
- [Game UI](#game-ui)
- [Graphics settings](#graphics-settings)
- [Scenes and quitting](#scenes-and-quitting)
- [Files in a built game](#files-in-a-built-game)
- [Log messages](#log-messages)
- [Common mistakes](#common-mistakes)
- [Where to import things from](#where-to-import-things-from)

The short examples without a `struct` go inside a function that has `ctx`, such as `update`.

## A first script

Right click in the Project panel, choose **Create > Rust Script** and give it a name. The editor makes
the file in the open folder and opens it in Zed. Save the file, and the open editor loads the new code.
All paths in this guide start in the folder of your project. Each project has its own `Assets` and
`Builds`, so a script of one project is not in the others.
The engine app (**File > Build Engine App**) has Rust inside, so its users write scripts without
installing anything.

```rust
use VOID::component::{Behaviour, ScriptContext};

#[derive(Behaviour)]
pub struct Spinner {
    /// Degrees per second.
    pub speed: f32,
}

impl Default for Spinner {
    fn default() -> Self {
        Self { speed: 90.0 }
    }
}

impl Behaviour for Spinner {
    fn update(&mut self, ctx: &mut ScriptContext) {
        let delta = ctx.engine.time.delta();
        ctx.transform().rotation.y += self.speed * delta;
    }
}
```

A script needs three things:

1. `#[derive(Behaviour)]` on a struct.
2. `Default`: the values of a new script. Use `#[derive(Default, Behaviour)]` when 0, `false` and
   empty are fine, or write it yourself as above.
3. `impl Behaviour for ...` with the functions you need. All of them are optional.

The file can be in any folder of `Assets`, and you can move it later. The editor finds it by itself,
also when you make it by hand. `Scripts.rs` in the project is the list of all scripts. The editor
writes it, so do not change it.

An object can have many scripts, but only one of each type.

## When your functions run

| Function | When |
|---|---|
| `start(&mut self, ctx)` | Once, before the first `update` |
| `update(&mut self, ctx)` | Every frame while the game plays |
| `on_click(&mut self, ctx)` | The `UiButton` of this object was clicked |
| `on_collision_enter(&mut self, ctx, other)` | This object started touching `other` |
| `on_collision_exit(&mut self, ctx, other)` | They stopped touching |
| `on_trigger_enter(&mut self, ctx, other)` | The same, when one of the two colliders is a trigger |
| `on_trigger_exit(&mut self, ctx, other)` | They are apart again |

`other` is an `EngineObject`, see [Objects and components](#objects-and-components).

The order in each frame: collisions, clicks, `start` and `update` of all scripts, physics,
transforms, camera, drawing.

- Scripts run only while the game plays, and only when the object and the script are active.
- A script that you add from code starts in the next frame.
- A script that panics is switched off, and the Console shows the line. The rest goes on.

## Fields in the Inspector

Public fields show in the Inspector and are saved with the scene.

```rust
use VOID::component::{Behaviour, ObjectRef, Ref, ScriptContext};
use VOID::physics::Rigidbody;
use glam::Vec3;

#[derive(Default, Behaviour)]
pub struct Enemy {
    pub health: i32,
    pub speed: f32,
    pub is_boss: bool,
    pub home: Vec3,
    pub title: String,
    pub target: ObjectRef,
    pub body: Ref<Rigidbody>,

    /// Public, but not in the Inspector and not saved.
    #[hide]
    pub score: i32,

    /// Private, but in the Inspector.
    #[show]
    armor: i32,

    /// Private: only for this script.
    timer: f32,
}

impl Behaviour for Enemy {
    fn update(&mut self, ctx: &mut ScriptContext) {
        self.timer += ctx.engine.time.delta();
    }
}
```

These types can show: `i32`, `f32`, `bool`, `Vec3`, `String`, `ObjectRef` and `Ref<...>`. A public
field of another type, such as a `Vec`, still works in code but does not show.

When you save a script, the fields in the Inspector keep their values. The others start again.

## Pointing to other objects and scripts

| Field | Accepts |
|---|---|
| `ObjectRef` | Any object |
| `Ref<Rigidbody>` | Only an object with that component |
| `Ref<MyScript>` | Only an object with that script |

Drag an object from the Hierarchy onto the field, or click the field to choose from a list.

| Call | Gives |
|---|---|
| `object_ref.get(ctx.scene)` | `Option<EngineObject>` |
| `reference.get(ctx.scene)` | `Option<&T>`, to read |
| `reference.get_mut(ctx.scene)` | `Option<&mut T>`, to change |
| `reference.object(ctx.scene)` | `Option<EngineObject>`, the object that has it |
| `ObjectRef::new(object)`, `Ref::new(object)` | A reference made in code |

All of them give `None` when nothing was chosen or the object is destroyed.

```rust
use VOID::component::{Behaviour, Ref, ScriptContext};

// brings in your other scripts
use super::*;

#[derive(Default, Behaviour)]
pub struct JumpBoost {
    pub ball: Ref<BallControl>,
}

impl Behaviour for JumpBoost {
    fn start(&mut self, ctx: &mut ScriptContext) {
        let Some(ball) = self.ball.get_mut(ctx.scene) else {
            warn!("no ball was chosen");
            return;
        };
        ball.jump = 10.0;
    }
}
```

Without `Ref`, a field such as `pub ball: BallControl` would be a new `BallControl` inside your
script, not the one on the other object. The compiler stops you and says what to write.

The main camera and the sun are normal objects, so you can drag them too. `ctx.scene.camera` and
`ctx.scene.light` are a shorter way to them.

## The script context: `ctx`

| Name | What it is |
|---|---|
| `ctx.object` | The object this script is on |
| `ctx.scene` | All objects, the camera, the light and physics |
| `ctx.engine` | Time, keyboard, mouse, gamepads, sound, shaders and scene loading |
| `ctx.transform()` | The transform of this object |
| `ctx.get_component::<T>()` | `Option<&T>` of this object |
| `ctx.get_component_mut::<T>()` | `Option<&mut T>` of this object |
| `ctx.add_component(component)` | Adds it to this object, or replaces the old one |

## Transform: move, turn, scale

| Name | What it is |
|---|---|
| `position` | `Vec3`, relative to the parent |
| `rotation` | `Vec3` in degrees around x, y and z |
| `scale` | `Vec3`, 1 is the normal size |
| `local_rotation()` | The rotation as a `Quat` |
| `set_local_rotation(quat)` | Sets the rotation from a `Quat` |
| `world_matrix()` | The place in the world, with all parents |
| `local_matrix()` | The place relative to the parent |
| `parent()`, `children()` | See [Parents and children](#parents-and-children) |

y is up. An object without rotation looks along -z.

```rust
use glam::Vec3;

let delta = ctx.engine.time.delta();
let transform = ctx.transform();

// along the axes of the world
transform.position += Vec3::X * 2.0 * delta;

// forward, where the object looks
let forward = transform.local_rotation() * Vec3::NEG_Z;
transform.position += forward * 2.0 * delta;

// the position in the world, also for a child
let in_world = transform.world_matrix().w_axis.truncate();
log!("{in_world}");
```

`world_matrix()` is from the last frame. It has the changes of this frame only after all scripts
ran.

To move an object that has a `Rigidbody`, use [forces or its velocity](#physics) instead.

## Time

| Call | Gives |
|---|---|
| `ctx.engine.time.delta()` | Seconds since the last frame |
| `ctx.engine.time.total()` | Seconds since the program started, not since Play |
| `ctx.engine.time.scale` | How fast the game runs: set it to 0 for a pause or 0.5 for slow motion |
| `ctx.engine.time.real_delta()` | Like `delta()`, but it also goes on in a pause, for menus |

In a pause `delta()` is 0, so do not divide by it. Particles, physics and effects stop, the game UI goes on,
and sounds keep playing until you pause them. The scale stays when you load another scene.

Multiply movement by `delta()`, so it has the same speed on every computer.

There is no wait function. Count the time in a field instead:

```rust
use VOID::component::{Behaviour, ScriptContext};

#[derive(Default, Behaviour)]
pub struct EveryTwoSeconds {
    timer: f32,
}

impl Behaviour for EveryTwoSeconds {
    fn update(&mut self, ctx: &mut ScriptContext) {
        self.timer += ctx.engine.time.delta();
        if self.timer < 2.0 {
            return;
        }
        self.timer = 0.0;
        log!("two seconds passed");
    }
}
```

## Keyboard and mouse

| Call | True |
|---|---|
| `ctx.engine.input.is_key_down(key)` | As long as the key is held |
| `ctx.engine.input.is_key_pressed(key)` | Only in the frame it went down |
| `ctx.engine.input.is_key_released(key)` | Only in the frame it went up |
| `ctx.engine.mouse.is_button_down(button)` | As long as the button is held |
| `ctx.engine.mouse.is_button_pressed(button)` | Only in the frame it went down |
| `ctx.engine.mouse.is_button_released(button)` | Only in the frame it went up |
| `ctx.engine.mouse.is_cursor_visible()` | While the mouse is free, not locked |

| Mouse value | What it is |
|---|---|
| `mouse.delta_x()`, `mouse.delta_y()` | Movement in this frame, only while the mouse is locked. y grows down |
| `mouse.x()`, `mouse.y()` | The place in the window, in pixels |

- **Keys:** `KeyCode::A` to `Z`, `Zero` to `Nine`, `Space`, `Enter`, `Escape`, `Tab`, `Backspace`,
  `Left`, `Right`, `Up`, `Down`, `LeftShift`, `LeftControl`, `LeftAlt`, `F1` to `F25`, `Keypad0` to
  `Keypad9` and more in `src/engine/core/key_code.rs`.
- **Buttons:** `MouseCode::LEFT`, `RIGHT` and `MIDDLE`.

```rust
use VOID::core::{KeyCode, MouseCode};

if ctx.engine.input.is_key_pressed(KeyCode::Space) {
    log!("jump");
}
if ctx.engine.mouse.is_button_down(MouseCode::LEFT) {
    log!("shooting");
}
```

In the editor, scripts get the keys and the mouse only while you are in the Game tab.

## Gamepad

Plug it in, also while the game runs. `player(1)` is the first gamepad, and there can be four. One that is
not connected has nothing down and its sticks at 0, so you do not have to ask first.

| Call | What it is |
|---|---|
| `player(1).is_button_down(button)` | As long as the button is held. Also `is_button_pressed` and `is_button_released` |
| `player(1).left_stick()`, `right_stick()` | A `Vec2`. x is 1 at the right, y is 1 at the top |
| `player(1).left_trigger()`, `right_trigger()` | From 0 to 1 |
| `player(1).is_connected()`, `name()` | The name is such as `Xbox Controller` |
| `count()` | How many are connected |
| `dead_zone` | How far a stick must move until it counts. 0.15 at first |
| `vibrate(1, strong, weak, seconds)` | Shakes the gamepad of player 1, see below |
| `stop_vibration(1)` | Ends it before its time |
| `vibration` | How strong every vibration is, from 0 to 1. For the options of a game |

The buttons are `GamepadButton::A`, `B`, `X`, `Y`, `LeftBumper`, `RightBumper`, `Back`, `Start`, `Guide`,
`LeftStick`, `RightStick`, `DpadUp`, `DpadRight`, `DpadDown` and `DpadLeft`. On a PlayStation gamepad `A` is
the cross, `B` the circle, `X` the square and `Y` the triangle.

```rust
use VOID::component::{Behaviour, ScriptContext};
use VOID::input::GamepadButton;

#[derive(Default, Behaviour)]
pub struct PadPlayer;

impl Behaviour for PadPlayer {
    fn update(&mut self, ctx: &mut ScriptContext) {
        let pad = ctx.engine.gamepads.player(1);
        let stick = pad.left_stick();
        let jumps = pad.is_button_pressed(GamepadButton::A);
        let step = ctx.engine.time.delta() * 5.0;
        ctx.transform().position.x += stick.x * step;
        ctx.transform().position.z -= stick.y * step;
        if jumps {
            ctx.engine.audio.play("Sounds/jump.wav");
        }
    }
}
```

### Vibration

```rust
use VOID::component::{Behaviour, ScriptContext};
use VOID::ecs::EngineObject;

#[derive(Default, Behaviour)]
pub struct Bump;

impl Behaviour for Bump {
    fn on_collision_enter(&mut self, ctx: &mut ScriptContext, _other: EngineObject) {
        // player 1, the strong motor, the weak motor, seconds
        ctx.engine.gamepads.vibrate(1, 1.0, 0.4, 0.25);
    }
}
```

The strong motor is slow and heavy, for hits and explosions. The weak one is fast and light, for small
things. A new vibration replaces the last one. It pauses while the window is not in front, and ends when
the game ends.

Xbox gamepads and the ones that work like them can shake. A PlayStation gamepad only can when a program such
as Steam shows it as an Xbox one. `player(1).can_vibrate()` tells it, and `vibrate` does nothing without one.

### Menus

The arrow keys, the D-pad and the left stick move between the buttons of the game UI. Enter and `A` click the
selected one, which has a white line around it. You do not have to write anything for it. The first
direction selects the highest button, and moving the mouse ends the selection.

| Call | What it does |
|---|---|
| `ctx.scene.select_button(Some(object))` | Selects a button, such as the first one when a menu opens |
| `ctx.scene.selected_button()` | The selected object, or `None` |

When a page of a menu closes and another one opens in the same frame, its first button is selected.

Is there a button on the screen while the player moves? Switch off **Navigation** of its `UiButton`, so the
arrow keys and `A` are only for the player.

## Playing with others

One player hosts and is number 1. The others connect to the address of the host. Every script and every player has
its own copy of the game, so a game sends what the others must know: where its player is, and what it did.

| `ctx.engine.network` | What it does |
|---|---|
| `.host(port, most_players)` | Opens a game. An `Err` has the reason |
| `.join(address, port)` | Starts to connect |
| `.stop()` | Leaves. The host ends the game for everybody |
| `.state()` | A `NetworkState`: `Off`, `Joining`, `Hosting` or `Joined` |
| `.is_host()`, `.id()`, `.players()` | The number of this player is 0 without a connection |
| `Network::addresses()` | The addresses of this computer that others can join |
| `.send(text, player)` | Always arrives, in the right order. `None` is for all the others |
| `.send_fast(text, player)` | Faster, but some get lost. For what comes again soon, such as a place |
| `.receive()` | The next `NetworkEvent`, or `None` |

```rust
fn update(&mut self, ctx: &mut ScriptContext) {
    while let Some(event) = ctx.engine.network.receive() {
        log!("{} from player {}: {}", event.name(), event.player(), event.text());
    }
}
```

- Let one player decide each thing, for example the host moves the enemies and everybody moves only themselves.
  The others show what they are told.
- A message can have up to 60,000 bytes. A fast one should stay under 1,200, or it gets lost more often.
- On the same Wi-Fi the address of the host is enough. Over the internet, all players use the same VPN, such as
  Radmin VPN or Tailscale, or the host opens the port for TCP and UDP on the router.
- Windows asks the host once if the game may use the network. The answer must be yes.
- The connection stays when another scene loads. It ends when you stop the game in the editor.
- Nothing is encrypted, and a player can send anything. Check what arrives before you use it.

## Sound

Put `.wav`, `.mp3`, `.ogg` or `.flac` files in your assets, for example in `Assets/Sounds`.

For a short sound that belongs to no object, call `audio`:

| Call | What it does |
|---|---|
| `ctx.engine.audio.play("Sounds/jump.wav")` | Plays it once |
| `ctx.engine.audio.play_with(sound, volume, pitch)` | Pitch 2 is twice as high and twice as fast |
| `ctx.engine.audio.play_at(sound, place, volume, pitch)` | From a place in the scene. Silent after 50 units |
| `ctx.engine.audio.volume` | Of everything, from 0 to 1 |

For music, and for sounds that you want to stop or that move, add an **AudioSource** to an object:

| `AudioSource` | What it is |
|---|---|
| `sound` | The file, an `Option<String>` |
| `play()`, `pause()`, `stop()` | `play` starts from the beginning, or goes on after `pause` |
| `is_playing()`, `time()` | The time is in seconds since the beginning of the file |
| `play_on_start`, `looping`, `volume`, `pitch` | You can change them while it plays |
| `in_3d` | On, it comes from the place of the object, and the main camera hears it |
| `near`, `far` | For 3D: the full volume up to `near`, and silent from `far` on |

```rust
use VOID::audio::AudioSource;
use VOID::component::{Behaviour, ScriptContext};
use VOID::core::KeyCode;

#[derive(Default, Behaviour)]
pub struct Radio;

impl Behaviour for Radio {
    fn start(&mut self, ctx: &mut ScriptContext) {
        ctx.add_component(AudioSource { looping: true, ..AudioSource::new("Sounds/music.ogg") });
    }

    fn update(&mut self, ctx: &mut ScriptContext) {
        let pressed = ctx.engine.input.is_key_pressed(KeyCode::M);
        let Some(music) = ctx.get_component_mut::<AudioSource>() else { return };
        if pressed {
            if music.is_playing() { music.pause() } else { music.play() }
        }
    }
}
```

- A sound ends when its object is destroyed or switched off. When a coin is destroyed as you take it, use
  `audio.play`.
- In an [effect with several parts](#effects-with-several-parts), give a part an `AudioSource`, and it plays
  at the time of that part.

## Objects and components

An `EngineObject` is a small id that you can copy and keep in a field. The scene owns the real data.

| Call | What it does |
|---|---|
| `scene.find_engine_object("Player")` | `Option<EngineObject>`, by name |
| `scene.objects()` | All objects |
| `scene.components_of::<T>()` | Every object with this component, and the component |
| `scene.create_engine_object(&name)` | A new object with only a transform. Panics when the name is taken |
| `scene.unique_name("Ball")` | A free name: `Ball`, then `Ball (1)`... |
| `scene.destroy_engine_object(object)` | Removes it and its children |
| `scene.contains(object)` | False after it was destroyed |
| `scene.name(object)` | Its name |
| `scene.rename(object, "Boss")` | False when the name is empty or taken |
| `scene.layer(object)`, `scene.set_layer(object, 3)` | Its layer, from 0 to 15. Each camera chooses the layers it sees |
| `scene.is_active(object)`, `scene.set_active(object, false)` | Switches one object off. Its children stay on, except in the game UI |

| Component call | What it does |
|---|---|
| `scene.transform(object)`, `scene.transform_mut(object)` | Its transform. Panics when the object was destroyed |
| `scene.get_component::<T>(object)` | `Option<&T>` |
| `scene.get_component_mut::<T>(object)` | `Option<&mut T>` |
| `scene.add_component(object, component)` | Adds it, or replaces the old one |
| `scene.remove_component::<T>(object)` | Removes it |
| `scene.set_component_active::<T>(object, false)` | Switches one component off |

Your scripts are components too, so `scene.get_component_mut::<BallControl>(object)` works.

This script makes a falling ball when B is pressed:

```rust
use VOID::component::{Behaviour, Material, Mesh, MeshRender, ScriptContext};
use VOID::core::KeyCode;
use VOID::geometry::Primitive;
use VOID::physics::{Collider, Rigidbody};
use glam::Vec3;

#[derive(Default, Behaviour)]
pub struct BallMaker;

impl Behaviour for BallMaker {
    fn update(&mut self, ctx: &mut ScriptContext) {
        if !ctx.engine.input.is_key_pressed(KeyCode::B) {
            return;
        }
        let name = ctx.scene.unique_name("Ball");
        let ball = ctx.scene.create_engine_object(&name);
        ctx.scene.transform_mut(ball).position = Vec3::new(0.0, 8.0, 0.0);

        // to see it: a mesh, a material and a MeshRender
        let mesh = Mesh::from_primitive(Primitive::Sphere { radius: 0.5, segments: 20, rings: 14 });
        let collider = Collider::fit_mesh(&mesh);
        ctx.scene.add_component(ball, mesh);
        ctx.scene.add_component(ball, Material::stander(ctx.engine));
        ctx.scene.add_component(ball, MeshRender::default());

        // to make it fall: a collider and a body
        ctx.scene.add_component(ball, collider);
        ctx.scene.add_component(ball, Rigidbody::default());
    }
}
```

### Prefabs

A prefab is an object that is saved in a file, with its children, components and scripts. Make one in
the editor, see [Prefabs](editor.md#prefabs), and a script can make copies of it while the game runs:

```rust
if let Some(enemy) = ctx.spawn("Enemy", Vec3::new(0.0, 1.0, 5.0)) {
    ctx.scene.transform_mut(enemy).rotation.y = 90.0;
}
```

`"Enemy"` is the file `Prefabs/Enemy.prefab`. For another folder use the whole name, such as
`"Enemies/Bat.prefab"`. When the file is missing you get `None`, and the Console says why. The copy is a
normal object: its scripts start in the next frame, and `ctx.scene.destroy_engine_object(enemy)` removes
it.

## Parents and children

| Call | What it does |
|---|---|
| `scene.set_parent(child, Some(parent))` | The child follows the parent, and stays where it is now |
| `scene.set_parent(child, None)` | It has no parent any more |
| `scene.children(object)` | Its children |
| `scene.root_objects()` | The objects without a parent object |
| `scene.attach_to_light(object)` | It follows the sun, as a child of its object |
| `scene.transform(object).parent()` | `None`, `Some(Parent::Object(parent))` or `Some(Parent::Light)` |

## Physics

An object needs a `Collider` to be solid, and also a `Rigidbody` to fall and be pushed. For 2D there
are `Collider2D` and `Rigidbody2D`, see [2D physics](#2d-physics).

### Rigidbody

| Field | Default | What it does |
|---|---|---|
| `mass` | 1 | Heavier is harder to push |
| `drag` | 0 | Slows the movement down |
| `angular_drag` | 0.05 | Slows the turning down |
| `use_gravity` | true | |
| `is_kinematic` | false | Only scripts move it. It pushes others, but nothing pushes it |
| `continuous` | false | For small and fast objects, so they do not pass through walls |
| `freeze_position` | all false | `[x, y, z]`: can not move along that axis |
| `freeze_rotation` | all false | `[x, y, z]`: can not turn around that axis |
| `velocity` | 0 | Units per second. Set it to throw the object |
| `angular_velocity` | 0 | Radians per second |

| Call | What it does |
|---|---|
| `Rigidbody::with_mass(3.0)` | A new one with this mass |
| `Rigidbody::flat()` | A new one that stays at its `z` position and only turns around z |
| `add_force(vec)` | A steady push. Call it in every `update` while it lasts |
| `add_impulse(vec)` | One hit, such as a jump |
| `add_torque(vec)` | A steady turn |
| `add_torque_impulse(vec)` | One hit that turns it |

```rust
use VOID::core::KeyCode;
use VOID::physics::Rigidbody;
use glam::Vec3;

let jump = ctx.engine.input.is_key_pressed(KeyCode::Space);
if let Some(body) = ctx.get_component_mut::<Rigidbody>() {
    body.add_force(Vec3::X * 10.0);
    if jump {
        body.add_impulse(Vec3::Y * 5.0 * body.mass);
    }
}
```

### Collider

| Field | Default | What it does |
|---|---|---|
| `shape` | a box of size 1 | See below |
| `center` | 0 | The middle of the shape, relative to the object |
| `is_trigger` | false | Others pass through it, and scripts get `on_trigger_enter` |
| `friction` | 0.5 | 0 is ice |
| `bounciness` | 0 | 1 gives all the speed back |

- **Shapes:** `ColliderShape::Box { size }`, `Sphere { radius }`, `Capsule { radius, height }` and
  `Mesh`. The height of a capsule is without the two half spheres.
- **New ones:** `Collider::new(shape)`, or `Collider::fit_mesh(&mesh)` for the simplest shape around
  a mesh.

### Touching

A coin that disappears when something touches it. Its collider needs **Is Trigger**, and one of the
two objects needs a `Rigidbody`.

```rust
use VOID::component::{Behaviour, ScriptContext};
use VOID::ecs::EngineObject;

#[derive(Default, Behaviour)]
pub struct Coin;

impl Behaviour for Coin {
    fn on_trigger_enter(&mut self, ctx: &mut ScriptContext, other: EngineObject) {
        log!("{} took the coin", ctx.scene.name(other));
        ctx.scene.destroy_engine_object(ctx.object);
    }
}
```

When the collider that touched is on a child, `other` is the parent with the `Rigidbody`.

### Raycast and gravity

`scene.physics.raycast(origin, direction, max_distance, ignore)` gives the first collider in the
way, without triggers. `ignore` is usually `Some(ctx.object)`, so the ray does not hit yourself.

```rust
use glam::Vec3;

let position = ctx.transform().world_matrix().w_axis.truncate();
let hit = ctx.scene.physics.raycast(position, Vec3::NEG_Y, 10.0, Some(ctx.object));
if let Some(hit) = hit {
    log!("{} is {} below", ctx.scene.name(hit.object), hit.distance);
}

ctx.scene.physics.gravity = Vec3::new(0.0, -3.0, 0.0);
```

A hit has `object`, `point`, `normal` and `distance`. A ray finds nothing before the first frame of
physics, so it does not work in the first `start`.

## Meshes and materials

To be visible, an object needs a `Mesh`, a `Material` and a `MeshRender`.

| Call | What it makes |
|---|---|
| `Mesh::from_primitive(Primitive::Cube)` | A built-in shape |
| `Mesh::new(&SphereGeo::new(radius, segments, rings))` | The same with your own sizes. Also `CubeGeo`, `CapsuleGeo` and `PlaneGeo` |
| `Mesh::from_geometry(geometry)` | Your own vertices. Missing normals are calculated |
| `Material::stander(ctx.engine)` | The default shader |
| `Material::from_name(ctx.engine, "Shaders/Water.shader")` | A shader by name. Panics when it does not exist |

The other shapes are `Primitive::Sphere { radius, segments, rings }`,
`Primitive::Capsule { radius, height, segments, rings }` and `Primitive::Plane { size, segments }`.

A shader file in `Assets` has its path as its name, such as `Shaders/Water.shader`. The built-in
ones are `Stander`, `StanderPBR`, `Lit`, `Reflect` and `Wave`.

`Lit` is the realistic one (PBR). `metallic` and `roughness` decide how it reflects light, and it can have
pictures for the color, the normals, metal, roughness, `occlusionMap` (dark gaps) and light. `tiling` and
`offset` repeat and move all of them.

| Material call | What it does |
|---|---|
| `set_uniform("color", value)` | Changes a value of the shader |
| `get_uniform("color")` | `Option<&UniformValue>` |
| `set_shader(shader)` | Another shader. Values with the same name and type stay |

The type must match the shader:

| In the shader | In Rust |
|---|---|
| `float` | `1.0` (`f32`) |
| `int` | `1` (`i32`) |
| `bool` | `true` |
| `vec2`, `vec3`, `vec4` | `Vec2`, `Vec3`, `Vec4` |
| `sampler2D` | `Rc<Texture>` |

A wrong name or type changes nothing and writes a warning.

The default shader has `color`, `ambientColor` (`Vec3`), `hasColor`, `hasLight`, `hasTexture`,
`isDirectional` (`bool`) and `texture_diffuse1` (a texture). Set `hasColor` to `false` to use
`color`: `true` shows the colors of the mesh.

```rust
use std::rc::Rc;

use VOID::component::Material;
use VOID::texture::{Texture, TextureSettings};
use glam::Vec3;

if let Some(material) = ctx.get_component_mut::<Material>() {
    material.set_uniform("hasColor", false);
    material.set_uniform("color", Vec3::new(1.0, 0.2, 0.2));
}

// load a picture once, in `start`, not in every `update`
match Texture::load("Assets/metal.jpg", TextureSettings::default(), true) {
    Ok(texture) => {
        if let Some(material) = ctx.get_component_mut::<Material>() {
            material.set_uniform("texture_diffuse1", Rc::new(texture));
            material.set_uniform("hasTexture", true);
        }
    }
    Err(e) => error!("{e}"),
}
```

The last value of `Texture::load` turns the picture upside down, which most pictures need.

## Sprites and 2D

**File > New 2D Scene** makes a scene with a flat camera. Drag a picture from the Project panel into
the Scene tab to make a sprite. The **2D** button, or the 2 key, switches the 2D view.

| `SpriteRender` | Default | What it is |
|---|---|---|
| `texture` | none | `Option<String>`, a file in `Assets`. None is a plain rectangle |
| `color` | white | `Vec4`. The picture is multiplied by it, the last value is the opacity |
| `size` | 1, 1 | Width and height in the world (`Vec2`) |
| `layer` | 0 | A higher layer is in front |
| `flip_x`, `flip_y` | false | Mirrors the picture |
| `pixel_art` | false | Sharp pixels |
| `columns`, `rows` | 1 | For a picture with many frames of the same size |
| `frame` | 0 | Which frame shows, from the top left |

Sprites have their own colors, so the light does not change them. On the same layer, the one with the
higher `z` is in front, and then the one that was created last.

An animation with the frames of one picture:

```rust
use VOID::component::{Behaviour, ScriptContext};
use VOID::sprite::SpriteRender;

#[derive(Behaviour)]
pub struct PlayFrames {
    pub frames_per_second: f32,
}

impl Default for PlayFrames {
    fn default() -> Self {
        Self { frames_per_second: 10.0 }
    }
}

impl Behaviour for PlayFrames {
    fn update(&mut self, ctx: &mut ScriptContext) {
        let frame = (ctx.engine.time.total() * self.frames_per_second) as u32;
        if let Some(sprite) = ctx.get_component_mut::<SpriteRender>() {
            // it starts again after the last frame
            sprite.frame = frame;
        }
    }
}
```

### 2D physics

`Rigidbody2D` and `Collider2D` have a world of their own, which only knows x and y. It is faster than
the 3D one. You choose for each object:

- **2D parts** on sprites are the normal choice for a 2D game.
- **3D parts** also work on a sprite, for a sprite that must touch 3D objects.
- One scene can have both. The 2D objects and the 3D objects never touch each other.
- One object can have only one kind. In the Inspector, **Convert To 2D** changes the parts of an object,
  and **GameObject > Convert Sprites To 2D Physics** changes all sprites of the scene.

| `Rigidbody2D` | Default | What it does |
|---|---|---|
| `mass`, `drag`, `angular_drag` | 1, 0, 0.05 | The same as in 3D |
| `gravity_scale` | 1 | 0 floats, 2 falls faster |
| `is_kinematic`, `continuous` | false | The same as in 3D |
| `freeze_position` | all false | `[x, y]` |
| `freeze_rotation` | false | Never turns over, good for a player |
| `velocity` | 0 | `Vec2`, units per second |
| `angular_velocity` | 0 | One number, radians per second |

`add_force` and `add_impulse` take a `Vec2`, and `add_torque` and `add_torque_impulse` take a number.

| `Collider2D` | Default | What it does |
|---|---|---|
| `shape` | a box of size 1 | `Collider2DShape::Box { size }`, `Circle { radius }`, `Capsule { radius, height }` or `Polygon` |
| `center` | 0 | `Vec2`, relative to the object |
| `is_trigger`, `friction`, `bounciness` | false, 0.5, 0 | The same as in 3D |
| `one_way` | false | Others jump through it from below and stand on it |

A new box that falls:

```rust
use VOID::physics::{Collider2D, Rigidbody2D};
use VOID::sprite::SpriteRender;
use glam::{Vec2, Vec3};

let sprite = SpriteRender { size: Vec2::new(1.0, 0.5), layer: 2, ..Default::default() };
let name = ctx.scene.unique_name("Box");
let object = ctx.scene.create_engine_object(&name);
ctx.scene.add_component(object, Collider2D::fit_bounds(sprite.bounds()));
ctx.scene.add_component(object, sprite);
ctx.scene.add_component(object, Rigidbody2D::default());
ctx.scene.transform_mut(object).position = Vec3::new(0.0, 5.0, 0.0);
```

`on_collision_enter`, `on_trigger_enter` and the others work for both kinds. A ray in the 2D world:

```rust
use glam::Vec2;

let position = ctx.transform().world_matrix().w_axis.truncate().truncate();
let hit = ctx.scene.physics_2d.raycast(position, Vec2::NEG_Y, 10.0, Some(ctx.object));
if let Some(hit) = hit {
    log!("{} is {} below", ctx.scene.name(hit.object), hit.distance);
}
ctx.scene.physics_2d.gravity = Vec2::new(0.0, -20.0);
```

`Player2d` in `Assets/Scripts/player_2d.rs` walks, jumps and moves the camera. Open the scene
`platformer` to try it.

## Camera and light

The main camera is a normal object with a `ViewCamera` whose `main` is on. It can be a child of the
player, and you can delete it or add others. `ctx.scene.camera` is a short way to it: a change there
moves the object, and moving the object changes it.

| Name | What it is |
|---|---|
| `transform.position` | Where it is |
| `transform.rotation` | Degrees. x looks down when it grows, y turns to the right |
| `front()`, `right()`, `up()` | Its directions |
| `projection` | `Projection::Perspective`, or `Projection::Orthographic` for 2D |
| `fov()`, `set_fov(70.0)` | The angle it sees, in degrees. For a perspective |
| `near`, `far` | Nothing closer or farther away is drawn. Keep `near` as big as you can when `far` is big |
| `size` | From the middle of an orthographic picture to its top, in units of the world |
| `speed`, `sensitivity` | For the built-in movement |
| `enabled` | `false` switches the built-in W A S D and mouse movement off |

`ctx.scene.light` is the same for the sun, an object with a `Lamp` of the kind `Sun`, which is called
**Directional** in the Inspector. It has `color` (`Vec3`), `intensity` (`f32`), `enabled` and
`transform`. It shines where its object looks, so rotate the object. With **From Position** on it shines
from its place to the middle of the world, as in scenes of older versions. Without a light, objects only keep their `ambientColor`. Switch **Has Light** off in a material to see its full
colors.

`ctx.scene.global_light` has `color` and `intensity`. It lights everything the same, also in the
shadows. The intensity 0 is none.

`ctx.scene.background` is `Background::Sky` or `Background::Color(color)`.

A flat 2D look, the same as you can choose in the Inspector of the main camera and of the **World**:

```rust
use VOID::camera::Projection;
use VOID::ecs::Background;
use glam::Vec3;

ctx.scene.camera.projection = Projection::Orthographic;
ctx.scene.camera.size = 5.0;
ctx.scene.background = Background::Color(Vec3::new(0.1, 0.2, 0.3));
```

With an orthographic camera, the built-in W and S keys move up and down, and the mouse does not turn it.

A camera that stays behind an object:

```rust
use VOID::component::{Behaviour, ObjectRef, ScriptContext};
use glam::Vec3;

#[derive(Default, Behaviour)]
pub struct CameraFollow {
    pub target: ObjectRef,
}

impl Behaviour for CameraFollow {
    fn start(&mut self, ctx: &mut ScriptContext) {
        ctx.scene.camera.enabled = false;
        ctx.scene.camera.transform.rotation = Vec3::new(20.0, 0.0, 0.0);
    }

    fn update(&mut self, ctx: &mut ScriptContext) {
        let Some(target) = self.target.get(ctx.scene) else { return };
        let position = ctx.scene.transform(target).world_matrix().w_axis.truncate();
        ctx.scene.camera.transform.position = position + Vec3::new(0.0, 3.0, 7.0);
    }
}
```

### The sky

Choose the **Sky** of a scene in the **World** (the globe button in the Hierarchy), or drop a picture on it.
It can be:

- **A folder with six pictures** named `right`, `left`, `top`, `bottom`, `front` and `back`, or `px`, `nx`,
  `py`, `ny`, `pz` and `nz`. They can be png, jpg, tga or bmp
- **One picture that goes around**, a panorama. It is 2 times as wide as high. Its middle is where a new
  camera looks
- **One picture with a cross** of six sides, 4 wide and 3 high

A script changes it with the name of the folder or picture in `Assets`:

```rust
ctx.scene.sky = "Skies/Night/".to_string();
ctx.scene.sky = "Skies/Sunset.jpg".to_string();
ctx.scene.sky.clear(); // the folder `skybox` again
```

Shiny materials and reflection probes show the new sky too. Loading big pictures takes a moment, so
change the sky when it does not disturb, such as behind a black screen. Files for HDR skies (`.hdr`,
`.exr`) can not be used, so save them as png or jpg first.

### Effects

`ctx.scene.effects` changes the finished picture. It works while **HDR and Glow** is on in the
Graphics Settings:

```rust
ctx.scene.effects.exposure = 1.5; // how bright the picture is, 1.0 changes nothing
ctx.scene.effects.glow = 1.0; // the light around bright things, 0.0 is none
ctx.scene.effects.glow_threshold = 1.0; // how bright a thing must be to glow, 1.0 is white
ctx.scene.effects.soft_highlights = false; // exact colors, as in a new 2D scene
```

These make the picture look like a film. Without a change they do nothing:

| Field of `effects` | What it does |
|---|---|
| `contrast`, `saturation` | 1.0 changes nothing. `saturation` 0.0 is gray |
| `tint` | A `Vec3`. All colors are multiplied by it |
| `vignette` | Darker corners of the picture |
| `ambient_occlusion` | Soft shadows in corners and where things touch (SSAO). 0 is off, 1 is normal. A new 3D scene has 1 |
| `ambient_occlusion_radius` | How far these shadows go, in the world |
| `sun_shafts` | Rays of light around the sun, where nothing covers it |
| `lens_flare` | Spots of light in the lens |
| `speed_blur` | Blurs the sides of the picture, as when moving fast |
| `fringe` | Colored edges at the sides, as in a real lens |
| `grain` | The noise of film |

Only things brighter than white glow. To make one, give a `Lit` material an **Emission** color and an
**Emission Strength** above 1, or a sprite a color above 1.0. In your own shader, write a color above
1.0 to `FragColor`:

```glsl
FragColor = vec4(color * 2.0, 1.0);
```

Keep the alpha between 0 and 1. Values above 8 count as 8.

### Effects over the whole picture

A `ScreenEffect` draws the shader of its object over the whole picture, and the shader knows how far
away everything is. Use it for clouds, haze, rain on the camera or a scan. Add a `Material` and a
`ScreenEffect` to an empty object:

| Field of `ScreenEffect` | What it is |
|---|---|
| `scale` | The size of its own picture. 0.5 is four times faster than 1 and less sharp |
| `smoothing` | How much of the last picture stays, from 0 to 0.98. It hides the noise of a fast shader |
| `order` | A higher one is on top |

This shader puts haze over far places:

```glsl
#vertex
#version 330 core
out vec2 place;
void main()
{
    place = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(place * 2.0 - 1.0, 0.0, 1.0);
}

#fragment
#version 330 core
in vec2 place;
out vec4 FragColor;

uniform sampler2D _Depth; // how far away the pixels are
uniform mat4 _ToWorld;    // from the picture to a place, seen from the camera
uniform vec3 color = vec3(0.6, 0.7, 0.8);
uniform float thickness = 0.01;

void main()
{
    vec4 found = _ToWorld * vec4(place * 2.0 - 1.0, texture(_Depth, place).r * 2.0 - 1.0, 1.0);
    float away = length(found.xyz / found.w);
    FragColor = vec4(color, 1.0 - exp(-away * thickness));
}
```

`_Frame` is an `int` that counts the pictures while `smoothing` is on. Shift your noise with it.

### Shared shader code

`#include "Shaders/Sky.glsl"` on its own line puts that file there. The name counts from `Assets`. Save
the shared file, and all shaders that use it change. **Build Game** finds these files too.

### Shadows

The sun throws shadows, a `Lamp` of the kind `Sun`. They come from the direction that it shines in.
Where it is does not matter.

```rust
use VOID::component::MeshRender;

ctx.scene.light.shadow_strength = 0.6; // 1.0 is dark, 0.0 is none
if let Some(render) = ctx.get_component_mut::<MeshRender>() {
    render.cast_shadows = false; // this object throws no shadow
}
```

`Stander` and `Lit` materials show shadows while **Is Directional** is on, and so does
`Lighting.shader`. Your own shader shows them when it has this line above `main`:

```glsl
float lightShadow(vec3 position, vec3 normal);
```

The engine adds the function. It gives 1 in the light and 0 in the shadow, so multiply your light
with it:

```glsl
float light = max(dot(N, L), 0.0) * lightShadow(fragPos, N);
```

`position` is the place in the world, and `normal` must have the length 1. See-through materials and
sprites throw no shadows.

### Lamps

A `Lamp` is a light at the place of its object. A scene can have as many as you want. When more than
32 of them light something in the picture, the nearest 32 to the camera shine.

| Field of `Lamp` | Default | What it is |
|---|---|---|
| `kind` | `Point` | `Point` shines to all sides, `Spot` shines forward in a cone, `Sun` lights everything from one side |
| `color` | a warm white | The color of the light |
| `intensity` | 1.0 | How bright it is close to the lamp |
| `range` | 10.0 | Nothing farther away gets light |
| `angle` | 50.0 | How wide the cone of a spot is, in degrees |
| `softness` | 0.3 | How much of the cone fades out to its edge, from 0 to 1 |
| `shadow_strength` | 1.0 | How dark the shadows of a spot or a sun are, 0 is none |
| `from_position` | false | A sun shines from its place to the middle of the world |

```rust
use VOID::lamp::Lamp;

let torch = ctx.scene.create_engine_object("Torch");
ctx.scene.add_component(torch, Lamp { range: 20.0, ..Lamp::spot() });

if let Some(lamp) = ctx.get_component_mut::<Lamp>() {
    lamp.intensity = 2.0;
}
```

A spot throws shadows while **Shadows** is on in the Graphics Settings. The 8 nearest spots to the
camera have them. Things closer to the lamp than 0.2 throw none, so a small bulb does not hide the
light. A point throws no shadows, so its light goes through walls. Sprites have their own colors and
get no light.

`Stander` and `Lit` materials get the light of the lamps, and so does `Lighting.shader`. Your own
shader gets it when it has these lines above `main`. Leave out the one that you do not need:

```glsl
vec3 lampLight(vec3 position, vec3 normal);
vec3 lampShine(vec3 position, vec3 normal, vec3 toEye, float sharpness);
```

The engine adds the functions. `lampLight` is the light on the surface, so multiply it with your
color. `lampShine` is the bright spot on a shiny surface, where a higher `sharpness` is smaller:

```glsl
vec3 toEye = normalize(viewPos - fragPos);
vec3 result = base * (light + lampLight(fragPos, N)) + lampShine(fragPos, N, toEye, 64.0);
```

### Reflection probes

A `ReflectionProbe` takes a picture of the scene all around it, and `Lit` materials near it reflect that
picture instead of the sky. Put one in the middle of a room with **GameObject > Light > Reflection
Probe**, and make its box as big as the room.

| Field | What it is |
|---|---|
| `size` | The box where it works |
| `box_projection` | The reflection fits the walls of the box. Good for rooms |
| `intensity` | How strong it is |
| `blend` | How softly it ends at the sides of the box |
| `resolution` | The size of the picture. Smooth metal needs more |
| `realtime` | Takes the picture again all the time, so moving things show too. Slower |

The 4 most important probes for the camera work at the same time. Without `realtime` a probe takes its
picture once. Your own shader gets the reflection with this line above `main`:

```glsl
vec3 worldReflection(vec3 position, vec3 direction, float roughness);
```

### More cameras

Add a `ViewCamera` to an object for a camera. It looks where the object looks, so a child of the
player follows the player. Cameras share the screen, or draw into a texture.

| Field of `ViewCamera` | What it is |
|---|---|
| `projection`, `fov`, `size`, `near`, `far` | The same as for the main camera |
| `main` | `ctx.scene.camera` is this one. When several are on, it is the first |
| `fly`, `speed`, `sensitivity` | W A S D and the mouse move the main camera |
| `target` | `ViewTarget::Screen` or `ViewTarget::Texture` |
| `output` | A `CameraOutput`: its place on the screen, see below |
| `texture`, `texture_width`, `texture_height` | The name and the size of its texture |

`ctx.scene.camera.output` is the same `CameraOutput` for the main camera, and
`ctx.scene.camera.shown = false` takes that one off the screen.

| `CameraOutput` | What it is |
|---|---|
| `area_position`, `area_size` | The lower left corner and the size of its area. The whole screen goes from 0 to 1 |
| `set_layout(Layout::LeftHalf)` | Sets both: `FullScreen`, `LeftHalf`, `RightHalf`, `TopHalf`, `BottomHalf`, `TopLeft`, `TopRight`, `BottomLeft`, `BottomRight` or `Corner` |
| `order` | A camera with a higher order is on top |
| `layers` | One bit for each layer that it sees |
| `show_ui`, `ui_scale` | If its area has the game UI, and how big it is. The UI already fits the area |

A split screen for two players:

```rust
use VOID::camera::{Layout, ViewCamera};
use VOID::component::{Behaviour, Ref, ScriptContext};

#[derive(Default, Behaviour)]
pub struct SplitScreen {
    pub left: Ref<ViewCamera>,
    pub right: Ref<ViewCamera>,
}

impl Behaviour for SplitScreen {
    fn start(&mut self, ctx: &mut ScriptContext) {
        ctx.scene.camera.shown = false;
        for (camera, layout) in [(self.left, Layout::LeftHalf), (self.right, Layout::RightHalf)] {
            if let Some(camera) = camera.get_mut(ctx.scene) {
                camera.output.set_layout(layout);
                camera.output.show_ui = true;
            }
        }
    }
}
```

**Layers** hide things from a camera. Put the UI of the first player on layer 1 and the one of the
second player on layer 2, and let each camera see only one of them:

```rust
use VOID::camera::{CameraOutput, ViewCamera};

if let Some(camera) = ctx.get_component_mut::<ViewCamera>() {
    camera.output.layers = CameraOutput::ALL_LAYERS & !(1 << 2);
}
```

**A texture** of a camera has the key `camera:` and its name. Choose it in the Inspector as the texture
of a material, a sprite or a UI image, or write it: `image.texture = Some("camera:Mirror".into());`

### Portals

A `Portal` turns the mesh of its object into a window. You see what is in front of the object with the
name in `exit`. **GameObject > Camera > Two Portals** makes a pair that lead to each other.

```rust
use VOID::view::Portal;

ctx.scene.add_component(ctx.object, Portal { exit: "Other Door".into() });
```

- You look out of the +Z side of the exit. A thin cube is a good shape for a portal.
- Each camera draws its 4 nearest portals, and portals inside a portal one more time. Each of them
  draws the scene again, so a few portals cost as much as a few cameras.
- A portal only shows the other side. To send the player through, a script changes the position.

## Particles

A `ParticleSystem` is an effect of many small pictures: fire, smoke, sparks, rain. In the editor, add
a ready one with **GameObject > Effects** and change it in the Inspector. It also shows without Play.
A script can start and stop it, or make a new one.

An explosion where this object is, which destroys itself after its last particle:

```rust
use VOID::component::{Behaviour, ScriptContext};
use VOID::core::KeyCode;
use VOID::particle::{ParticlePreset, ParticleSystem};

#[derive(Default, Behaviour)]
pub struct Exploder;

impl Behaviour for Exploder {
    fn update(&mut self, ctx: &mut ScriptContext) {
        if !ctx.engine.input.is_key_pressed(KeyCode::E) {
            return;
        }
        let place = ctx.transform().position;
        let boom = ctx.scene.create_engine_object("Boom");
        ctx.scene.transform_mut(boom).position = place;
        let explosion = ParticleSystem {
            looping: false,
            destroy_on_end: true,
            ..ParticlePreset::Explosion.system()
        };
        ctx.scene.add_component(boom, explosion);
    }
}
```

| Call | What it does |
|---|---|
| `play()` | Starts from the beginning. The particles in the air stay |
| `stop()` | Makes no new ones. The ones in the air finish their life |
| `clear()` | Removes all particles |
| `emit(20)` | Makes 20 now, also when it is stopped |
| `is_playing()`, `count()` | If it makes new ones, and how many there are |

| Field | What it is |
|---|---|
| `play_on_start`, `looping`, `duration` | When it plays. `duration` is one round in seconds |
| `rate`, `burst` | New ones in a second, and how many at once in every round |
| `max_particles` | Never more than this, and never more than 200,000 |
| `destroy_on_end` | Destroys the object at the end, while the game plays |
| `shape` | `EmitShape::Cone`, `Sphere`, `Circle` or `Box`, with `radius`, `angle` and `box_size` |
| `flat` | Everything stays in a plane, for 2D |
| `local` | The particles follow the object. If not, they stay behind when it moves |
| `lifetime`, `speed`, `size` | Of each particle. `lifetime_random` and so on is how much it differs, from 0 to 1 |
| `gravity`, `drag`, `spin` | 1 falls like everything else, how fast the air stops them, degrees in a second |
| `texture`, `columns`, `rows` | A picture, or one with many frames that play once in a life |
| `random_frame`, `pixel_art` | Each particle keeps one frame, and sharp pixels |
| `blend` | `ParticleBlend::Normal` for smoke, `Add` for fire: it makes what is behind it brighter |
| `color`, `brightness` | More than 1 glows |
| `colors`, `sizes` | How both change in a life: `OverLife::line(1.0, 0.0)` or `OverLife::new(&[(0.0, a), (0.3, b)])` |
| `stretch` | Makes fast ones longer, for sparks and rain |
| `layer` | Which is in front, together with the sprites |

Many are fast: 10,000 take about 2 ms of a frame, and 100,000 about 9 ms, on the computer that the
engine is made on. Big ones that cover the whole screen cost more. They get no light from lamps, throw
no shadows and do not touch other things.

## Effects with several parts

An explosion is more than particles: a flash of light, then fire and sparks, then smoke. An
`EffectPlayer` plays them together. Every object below it with an `EffectPart` is there only in its own
time: its lamp, mesh or sprite can be seen, and its `ParticleSystem` throws particles.
**GameObject > Effects > Big Explosion** is a ready one, and the
[editor guide](editor.md#effects-with-parts) shows the timeline.

To use one effect many times, make it in the editor, switch off **Play On Start**, and let a script play
a copy of it:

```rust
use VOID::component::{Behaviour, ObjectRef, ScriptContext};
use VOID::ecs::EngineObject;
use VOID::vfx::EffectPlayer;

#[derive(Default, Behaviour)]
pub struct Rocket {
    pub explosion: ObjectRef,
}

impl Behaviour for Rocket {
    fn on_collision_enter(&mut self, ctx: &mut ScriptContext, _other: EngineObject) {
        let Some(template) = self.explosion.get(ctx.scene) else { return };
        let place = ctx.transform().position;
        let boom = ctx.scene.copy_object(template);
        ctx.scene.transform_mut(boom).position = place;
        if let Some(effect) = ctx.scene.get_component_mut::<EffectPlayer>(boom) {
            effect.destroy_on_end = true;
            effect.play();
        }
    }
}
```

| `EffectPlayer` | What it is |
|---|---|
| `play()`, `stop()` | Starts from the beginning, and ends all parts. Particles in the air finish their life |
| `is_playing()`, `time()` | The time is in seconds since it started |
| `play_on_start`, `looping`, `loop_delay` | `loop_delay` is how many seconds a loop waits |
| `destroy_on_end` | Destroys the object after the last particle, while the game plays |

| `EffectPart` | What it is |
|---|---|
| `start`, `length` | In seconds. The effect lasts until its last part ends |
| `fade_in`, `fade_out` | For a lamp or a sprite: how many seconds it gets brighter and darker |
| `start_scale`, `end_scale` | For a mesh or a sprite: it grows or shrinks. 1 is the normal size |

- `ctx.scene.copy_object(object)` copies everything below it too, but not the scripts in Rust.
- The player decides when the particles start, so `play_on_start` of a part is not used.
- A part changes only its own object, not the ones below it. A Directional lamp is always on, and a mesh
  can not fade.
- A part with an `AudioSource` plays its sound when it starts. The sound may be longer than the part.

## Game UI

Make UI in the editor with **GameObject > UI**, and change it from scripts.

| Component | Fields |
|---|---|
| `RectTransform` | `anchor`, `position`, `size` (`Vec2`), `grow`, `fit`. For a screen of 1280 x 720; it grows and shrinks with the window |
| `UiText` | `text`, `size`, `color` (`Vec4`), `align`, `shadow` |
| `UiImage` | `color`, `texture` (`Option<String>`, a file in `Assets`), `fill` (0 to 1), `rounding` |
| `UiButton` | `action`: `ButtonAction::None`, `LoadScene(name)` or `Quit`. `navigation`: the arrow keys and gamepads can select it |
| `UiLayout` | Arranges the elements below it, see **Automatic layout** |

- **Anchors:** `TopLeft`, `Top`, `TopRight`, `Left`, `Center`, `Right`, `BottomLeft`, `Bottom`,
  `BottomRight` and `Stretch`, which fills the parent.
- **Position:** from the anchor, to the right and up.
- **Colors:** red, green, blue and opacity, from 0 to 1.

**Arabic** works in `UiText` as it is, also together with numbers and English. The letters join and go
from right to left. Set `align` to `Align::Right` for Arabic text, because it does not change by itself:

```rust
use VOID::ui::{Align, UiText};

let score = 150;
if let Some(label) = ctx.get_component_mut::<UiText>() {
    label.text = format!("النقاط: {score}");
    label.align = Align::Right;
}
```

### Automatic layout

Add a **UiLayout** to an object, and it arranges the elements below it. They need no positions, and
when you add, hide or remove one, the others move by themselves.

| Field of `UiLayout` | What it does |
|---|---|
| `kind` | `Row` next to each other, `Column` under each other, or `Grid` |
| `columns` | How many are in one row of a Grid |
| `spacing`, `padding` | The space between the elements, and between them and the sides |
| `align` | Along the layout: `Start`, `Center`, `End` or `SpaceBetween` |
| `cross_align` | Across it: `Start`, `Center`, `End` or `Stretch`, which makes them as big as the layout |

Two fields of `RectTransform` are for this:

- `grow`: the element takes the space that is left in a row or a column. With 2 it gets twice as much
  as one with 1. A health bar beside a name uses it.
- `fit`: a text is as big as its words, and a layout as big as what is in it.

An element with the anchor `Stretch` stays out of the layout and fills it, such as a background.

A menu with a button for each level:

```rust
use VOID::component::{Behaviour, ScriptContext};
use glam::{Vec2, Vec4};
use VOID::ui::{Anchor, CrossAlign, RectTransform, UiButton, UiImage, UiLayout, UiLayoutKind, UiText};

#[derive(Default, Behaviour)]
pub struct LevelMenu {
    pub levels: i32,
}

impl Behaviour for LevelMenu {
    fn start(&mut self, ctx: &mut ScriptContext) {
        let menu = ctx.object;
        let layout = UiLayout::new(UiLayoutKind::Column, 10.0, 20.0);
        let layout = UiLayout { cross_align: CrossAlign::Stretch, ..layout };
        ctx.scene.add_component(menu, layout);
        for level in 1..=self.levels {
            let button = ctx.scene.create_engine_object(&format!("Level {level}"));
            ctx.scene.set_parent(button, Some(menu));
            let rect = RectTransform::new(Anchor::Center, Vec2::ZERO, Vec2::new(200.0, 50.0));
            ctx.scene.add_component(button, rect);
            let blue = Vec4::new(0.2, 0.5, 0.9, 1.0);
            ctx.scene.add_component(button, UiImage { color: blue, ..Default::default() });
            let text = format!("Level {level}");
            ctx.scene.add_component(button, UiText { text, ..Default::default() });
            ctx.scene.add_component(button, UiButton::default());
        }
    }
}
```

The order is the one of the Hierarchy. `ctx.scene.set_child_index(object, 0)` makes an element the first.

A health bar uses `fill`:

```rust
use VOID::component::{Behaviour, Ref, ScriptContext};
use VOID::ui::{UiImage, UiText};

#[derive(Default, Behaviour)]
pub struct HealthBar {
    pub health: f32,
    pub bar: Ref<UiImage>,
    pub label: Ref<UiText>,
}

impl Behaviour for HealthBar {
    fn update(&mut self, ctx: &mut ScriptContext) {
        if let Some(bar) = self.bar.get_mut(ctx.scene) {
            bar.fill = self.health / 100.0;
        }
        if let Some(label) = self.label.get_mut(ctx.scene) {
            label.text = format!("{:.0} HP", self.health);
        }
    }

    /// When this object is also a button.
    fn on_click(&mut self, _ctx: &mut ScriptContext) {
        self.health = 100.0;
    }
}
```

With **Lock mouse on Play** on, the mouse is free while a button is visible and locks again when there
is none.

## Graphics settings

```rust
use VOID::graphics::Quality;

ctx.engine.graphics.set_quality(Quality::Low);
ctx.engine.graphics.anti_aliasing = 4; // 0 is off, or 2, 4, 8
ctx.engine.graphics.texture_sharpness = 16; // 1 is off
ctx.engine.graphics.shadows = 2048; // 0 is off, or 1024, 2048, 4096
ctx.engine.graphics.shadow_distance = 60.0; // how far from the camera
ctx.engine.graphics.hdr = true; // light brighter than white, and glow
ctx.engine.graphics.ambient_occlusion = true; // soft shadows in corners
ctx.engine.graphics.render_scale = 0.75; // 1.0 is full size
ctx.engine.graphics.vsync = false;
ctx.engine.graphics.fps_limit = 60; // 0 is no limit
```

`set_quality` changes anti-aliasing, texture sharpness, shadows, HDR, ambient occlusion and render scale. A change works from the next
frame on. A finished game keeps it for the next time. In the editor, **Stop** brings back the values of
**Edit > Graphics Settings**.

A computer with two graphics cards can run the game on either one. `graphics.card` is
`GraphicsCard::Automatic`, `PowerSaving` or `Fast`, from `VOID::graphics_card`. This one works from the
next start of the game on, so tell the player.

## Scenes and quitting

```rust
// opens Assets/Scenes/level2.scene after this frame
ctx.engine.load_scene("level2");
```

```rust
// closes a built game. In the editor it is the same as Stop
ctx.engine.quit_game();
```

Loading a scene replaces all objects and scripts, so their values are gone.

## Files in a built game

**Build Game** adds only the files that your game uses. It starts at the first scene and follows the
scenes, models, pictures, shaders and scripts that are named there. For scripts, it reads the texts in
the code, such as `"Textures/gun.png"` or `format!("level{number}")`.

A name that the code puts together in another way can not be found. Put such files in
`Assets/Resources`: everything in that folder is always in the game.

After a build, the Console lists the files that were left out.

## Log messages

```rust
let speed = 4.5;
log!("speed is {speed}");
warn!("no target was chosen");
error!("health is below zero: {}", -3);
```

They work like `println!` and need no import. The editor shows them in the Console, and a click opens
the line in Zed. A built game writes them to `log.txt` next to the `.exe`.

## Common mistakes

**"cannot borrow as mutable".** `ctx.transform()` and `get_component_mut` borrow all of `ctx`. Read
the other values first:

```rust
let delta = ctx.engine.time.delta(); // before
let transform = ctx.transform();
transform.position.y += delta;
```

**A script can not find itself.** While a script runs, `get_component` of its own type gives `None`.
Use `self`. For the same reason, a `Ref` to the script itself gives `None`.

**`unwrap()` on something that can be missing.** It panics and switches the script off. Use `if let`
or `let ... else`, as in the examples.

**Loading in `update`.** Textures and shaders belong in `start`, or the game loads them again in every
frame.

**`loop {}` without an end.** It freezes the editor, because all scripts run one after another.

## Where to import things from

| Line | What it brings |
|---|---|
| `use VOID::component::{...};` | `Behaviour`, `ScriptContext`, `ObjectRef`, `Ref`, `Transform`, `Parent`, `Mesh`, `Material`, `MeshRender` |
| `use VOID::core::{...};` | `KeyCode`, `MouseCode` |
| `use VOID::input::GamepadButton;` | The buttons of a gamepad |
| `use VOID::audio::AudioSource;` | Music, and sounds of an object |
| `use VOID::ecs::{...};` | `EngineObject`, `Scene` |
| `use VOID::geometry::{...};` | `Primitive`, `Geometry`, `CubeGeo`, `SphereGeo`, `CapsuleGeo`, `PlaneGeo` |
| `use VOID::physics::{...};` | `Rigidbody`, `Collider`, `ColliderShape`, `RaycastHit` |
| `use VOID::lamp::{...};` | `Lamp`, `LampKind` |
| `use VOID::particle::{...};` | `ParticleSystem`, `ParticlePreset`, `EmitShape`, `ParticleBlend`, `OverLife` |
| `use VOID::vfx::{...};` | `EffectPlayer`, `EffectPart`, `EffectPreset` |
| `use VOID::sprite::SpriteRender;` | A picture in the world, for 2D |
| `use VOID::ui::{...};` | `RectTransform`, `Anchor`, `UiText`, `Align`, `UiImage`, `UiButton`, `ButtonAction`, `UiLayout`, `UiLayoutKind`, `LayoutAlign`, `CrossAlign` |
| `use VOID::texture::{...};` | `Texture`, `TextureSettings` |
| `use VOID::shader::{...};` | `Shader`, `UniformValue` |
| `use VOID::camera::{...};` | `ViewCamera`, `ViewTarget`, `CameraOutput`, `Layout`, `Projection` |
| `use VOID::view::Portal;` | A window to another place |
| `use VOID::camera::Camera;` | Needed for `camera.position()`, `view_matrix()` and `projection_matrix()` |
| `use glam::{...};` | `Vec2`, `Vec3`, `Vec4`, `Quat`, `Mat4` |
| `use super::*;` | Your other scripts |

## Not there yet

The engine has no animation (a sprite can change its `frame`, see above), so scripts have no calls
for it.
