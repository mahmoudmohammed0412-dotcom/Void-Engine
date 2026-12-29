# Lua scripting guide

Lua is the easy way to write scripts. A change works as soon as you save the file, while the
editor stays open and also while the game plays. Nothing has to compile.

- [A first script](#a-first-script)
- [When your functions run](#when-your-functions-run)
- [Fields in the Inspector](#fields-in-the-inspector)
- [Pointing to other objects and scripts](#pointing-to-other-objects-and-scripts)
- [Vectors](#vectors)
- [Transform](#transform)
- [Time, keyboard and mouse](#time-keyboard-and-mouse)
- [Objects and components](#objects-and-components)
- [Physics](#physics)
- [Materials](#materials)
- [Sprites](#sprites)
- [Game UI](#game-ui)
- [Camera, light and background](#camera-light-and-background)
- [Graphics settings](#graphics-settings)
- [Scenes](#scenes)
- [Log messages and errors](#log-messages-and-errors)
- [Lua or Rust](#lua-or-rust)

## A first script

Right click in the Project panel, choose **Create > Lua Script** and give it a name. The editor makes the
file in the open folder and opens it in Zed. You can move it to any other folder of `Assets` later.

```lua
-- degrees per second
speed = 90

function update(dt)
    transform.rotation.y = transform.rotation.y + speed * dt
end
```

Then drag the file on an object, or use **Add Component > Scripts**. Press **Play**.

Lua is a small language. The most important rules:

- `local` makes a variable that only this file or function sees.
- "Not equal" is `~=`, and `and`, `or`, `not` are words.
- Texts are joined with two points: `"Score: " .. score`.
- Blocks end with `end`. There is no `+=`, write `x = x + 1`.

## When your functions run

Write only the ones you need.

| Function | When |
|---|---|
| `start()` | Once, before the first `update` |
| `update(dt)` | Every frame. `dt` is the time since the last one, in seconds |
| `on_collision_enter(other)`, `on_collision_exit(other)` | The object touches another one, or stops touching it |
| `on_trigger_enter(other)`, `on_trigger_exit(other)` | The same, when one of the two is a trigger |
| `on_click()` | The object has a `UiButton` and was clicked |

The code outside of functions runs before the scene is ready. It can set values, but `object`,
`scene` and `input` only work inside functions.

## Fields in the Inspector

Every variable at the top of the file without `local` shows in the Inspector:

```lua
speed = 5               -- a number
title = "Door"          -- a text
is_open = false         -- a checkbox
offset = vec3(0, 1, 0)  -- three numbers
target = Object         -- an object
body = Ref("Rigidbody") -- an object with this component

local timer = 0         -- hidden
```

A value that you change in the Inspector belongs to that object. Objects where you did not change
it use the value of the file, also when you change the file later.

While the game plays, the Inspector shows the real values, and you can change them.

## Pointing to other objects and scripts

`Object` and `Ref("Name")` make a field. Drag an object from the Hierarchy on it. The name can be
a component or another script, in Lua or in Rust.

```lua
target = Object
health = Ref("Health")

function update(dt)
    -- an empty field is nil
    if target then
        transform:look_at(target.transform.position)
    end
end

function on_collision_enter(other)
    if health then
        health.hurt(10)
    end
end
```

`Health.lua` has the function:

```lua
points = 100

function hurt(amount)
    points = points - amount
    if points <= 0 then
        object:destroy()
    end
end
```

The functions and variables of another Lua script are used with a point. Of a Rust script, only
the `pub` fields can be read and changed.

Without a field: `scene.find("Player")` finds an object by its name, and
`object:get("Health")` finds a script or a component. Both give `nil` when there is none.

## Vectors

`vec2`, `vec3` and `vec4` make vectors. `vec3(1)` is the same as `vec3(1, 1, 1)`.

```lua
local a = vec3(1, 2, 3)
local b = a * 2 + vec3(0, 1, 0)
a.x = 5
log(a, b, a == b)
```

| Function | What it gives |
|---|---|
| `v:length()` | The length |
| `v:normalize()` | The same direction with length 1 |
| `a:distance(b)` | How far apart two positions are |
| `a:dot(b)`, `a:cross(b)` | The products |
| `a:lerp(b, 0.5)` | The middle of the two. 0 is `a`, 1 is `b` |
| `v:copy()` | A new vector, see below |

Colors are vectors too, with `r`, `g`, `b` and `a`.

A vector that you read from a component still belongs to it, so `transform.position.x = 5` moves
the object. Use `copy()` when you want to change it without that:

```lua
local place = transform.position:copy()
place.y = 0
```

## Transform

| Name | What it is |
|---|---|
| `position`, `rotation`, `scale` | `vec3`, relative to the parent. The rotation is in degrees |
| `forward`, `right`, `up` | The directions of the object, read only |
| `world_position` | The position in the world, from the last frame, read only |
| `look_at(position)` | Turns the object to a position |

```lua
speed = 4

function update(dt)
    transform.position = transform.position + transform.forward * speed * dt
end
```

`transform` is the one of this object. Another one is `other.transform`.

## Time, keyboard and mouse

| Name | What it is |
|---|---|
| `time.delta()`, `time.total()` | Seconds since the last frame, and since the start |
| `time.set_scale(0)`, `time.scale()` | 0 pauses the game, 0.5 is slow motion, 1 is normal. Then `dt` is 0 in a pause, so do not divide by it |
| `time.real_delta()` | Like `delta`, but it also goes on in a pause, for menus |
| `input.is_key_down("W")` | True as long as the key is held |
| `input.is_key_pressed("Space")` | True only in the frame when it goes down |
| `input.is_key_released("E")` | True only in the frame when it goes up |
| `input.is_any_key_pressed()` | Any key |
| `mouse.is_button_down("Left")` | Also `is_button_pressed` and `is_button_released`, with `"Right"` and `"Middle"` |
| `mouse.x()`, `mouse.y()` | The position in the window |
| `mouse.delta_x()`, `mouse.delta_y()` | How far it moved |
| `mouse.hide_cursor()`, `mouse.show_cursor()` | Locks and frees the mouse |
| `mouse.is_cursor_visible()` | False when it is locked |

The names of the keys are `A` to `Z`, `0` to `9`, `Space`, `Enter`, `Escape`, `Tab`, `Left`,
`Right`, `Up`, `Down`, `LeftShift`, `LeftControl`, `LeftAlt`, `F1`...

## Playing with others

One player hosts and is number 1. The others connect to the address of the host. Every script and every player has
its own copy of the game, so a game sends what the others must know: where its player is, and what it did.

| Lua | What it does |
|---|---|
| `network.host(port, players)` | Opens a game. Returns `true`, or `nil` and the reason |
| `network.join(address, port)` | Starts to connect |
| `network.stop()` | Leaves. The host ends the game for everybody |
| `network.state()` | `"off"`, `"joining"`, `"hosting"` or `"joined"` |
| `network.is_host()`, `network.id()` | The number of this player, 0 without a connection |
| `network.players()` | The numbers of all players |
| `network.addresses()` | The addresses of this computer that others can join |
| `network.send(text, player)` | Always arrives, in the right order. Without a player it is for all the others |
| `network.send_fast(text, player)` | Faster, but some get lost. For what comes again soon, such as a place |
| `network.receive()` | The next event, or `nil` when there is none |

An event has a `kind`, a `player` and a `text`. The kinds are `"joined"`, `"left"`, `"message"` and `"closed"`. The
text of `"closed"` is the reason.

```lua
local others = {}

function update()
    local p = object.transform.position
    network.send_fast(string.format("%.2f %.2f %.2f", p.x, p.y, p.z))

    local event = network.receive()
    while event do
        if event.kind == "message" then
            local x, y, z = event.text:match("(%S+) (%S+) (%S+)")
            others[event.player] = others[event.player] or scene.find("Other Player"):clone("Player " .. event.player)
            others[event.player].transform.position = vec3(tonumber(x), tonumber(y), tonumber(z))
        elseif event.kind == "left" and others[event.player] then
            others[event.player]:destroy()
            others[event.player] = nil
        end
        event = network.receive()
    end
end
```

- Let one player decide each thing, for example the host moves the enemies and everybody moves only themselves.
  The others show what they are told.
- A message can have up to 60,000 bytes. A fast one should stay under 1,200, or it gets lost more often.
- On the same Wi-Fi the address of the host is enough. Over the internet, all players use the same VPN, such as
  Radmin VPN or Tailscale, or the host opens the port for TCP and UDP on the router.
- Windows asks the host once if the game may use the network. The answer must be yes.
- The connection stays when another scene loads. It ends when you stop the game in the editor.
- Nothing is encrypted, and a player can send anything. Check what arrives before you use it.

## Gamepad

| Name | What it is |
|---|---|
| `gamepad.is_button_down("A")` | Also `is_button_pressed` and `is_button_released` |
| `gamepad.left_stick()`, `right_stick()` | A `vec2`. x is 1 at the right, y is 1 at the top |
| `gamepad.left_trigger()`, `right_trigger()` | From 0 to 1 |
| `gamepad.is_connected()`, `name()` | The name is such as `Xbox Controller` |
| `gamepad.count()` | How many are connected, up to four |
| `gamepad.set_dead_zone(0.15)` | How far a stick must move until it counts |
| `gamepad.vibrate(strong, weak, seconds)` | Shakes it. Strong and weak are from 0 to 1 |
| `gamepad.stop_vibration()` | Ends it before its time |
| `gamepad.can_vibrate()` | Whether this gamepad can shake |
| `gamepad.set_vibration(0.5)`, `gamepad.vibration()` | How strong every vibration is, for the options of a game |

All of them take the number of the player at the end, such as `gamepad.is_button_down("A", 2)` and
`gamepad.left_stick(2)` or `gamepad.vibrate(1, 0.4, 0.25, 2)`. Without it, they are about player 1.
`count`, `set_dead_zone` and `set_vibration` are for all players.

The buttons are `A`, `B`, `X`, `Y`, `LeftBumper`, `RightBumper`, `Back`, `Start`, `Guide`, `LeftStick`,
`RightStick`, `DpadUp`, `DpadRight`, `DpadDown` and `DpadLeft`. On a PlayStation gamepad `A` is the cross,
`B` the circle, `X` the square and `Y` the triangle.

```lua
speed = 5

function update(dt)
    local stick = gamepad.left_stick()
    transform.position = transform.position + vec3(stick.x, 0, -stick.y) * speed * dt
    if gamepad.is_button_pressed("A") then
        audio.play("Sounds/jump.wav")
    end
end
```

The strong motor is slow and heavy, for hits. The weak one is fast and light. Xbox gamepads and the ones that
work like them can shake. A PlayStation gamepad only can when a program such as Steam shows it as an Xbox one.

```lua
function on_collision_enter(other)
    gamepad.vibrate(1, 0.4, 0.25)
end
```

### Menus

The arrow keys, the D-pad and the left stick move between the buttons of the game UI, and Enter or `A` clicks the
selected one. It works without a script. `scene.select_button(object)` selects a button, such as the first one when
a menu opens, and `scene.selected_button()` is the selected object or `nil`.

For a button that shows while the player moves, switch off **Navigation** in the Inspector, or write
`object:get("UiButton").navigation = false`.

## Sound

Put `.wav`, `.mp3`, `.ogg` or `.flac` files in your assets, for example in `Assets/Sounds`.

| Name | What it does |
|---|---|
| `audio.play("Sounds/jump.wav", volume, pitch)` | Plays it once. Volume and pitch can be left out |
| `audio.play_at("Sounds/boom.wav", vec3(1, 0, 5), volume, pitch)` | From a place in the scene. Silent after 50 units |
| `audio.set_volume(0.5)`, `audio.volume()` | Of everything, from 0 to 1 |

For music, and for sounds that you want to stop or that move, add an `AudioSource` to an object:

```lua
function start()
    local music = object:add("AudioSource")
    music.sound = "Sounds/music.ogg"
    music.looping = true
end

function update(dt)
    if input.is_key_pressed("M") then
        local music = object:get("AudioSource")
        if music.is_playing then music:pause() else music:play() end
    end
end
```

It has `play()`, `pause()`, `stop()`, `sound`, `volume`, `pitch`, `looping`, `play_on_start`, `in_3d`, `near`
and `far`, and to read `is_playing` and `time`. The [Rust guide](scripting.md#sound) explains them.

## Objects and components

| Name | What it does |
|---|---|
| `object` | The object of this script |
| `scene.create("Name")` | A new empty object |
| `scene.spawn("Enemy", vec3(0, 1, 0))` | A copy of a prefab, see below |
| `scene.create("Name", "Sphere")` | One with a shape, a material and a collider. Also `Cube`, `Capsule` and `Plane` |
| `scene.find("Name")` | An object by its name, or `nil` |
| `scene.objects()` | A list of all objects |
| `o.name`, `o.active`, `o.parent` | Can be read and changed. `o.parent = nil` makes it a root object |
| `o.layer` | From 0 to 15. Each camera chooses the layers it sees |
| `o.transform` | Its Transform |
| `o:get("Rigidbody")` | A component or a script, or `nil` |
| `o:add("Rigidbody")` | Adds a component or a Lua script, and returns it |
| `o:remove("Rigidbody")` | Removes it |
| `o:set_enabled("MeshRender", false)` | Switches a component or a script off or on |
| `o:children()` | A list of its children |
| `o:clone()` | A copy with its children. Scripts in Rust are left out |
| `o:destroy()` | Destroys it and its children |
| `o:exists()` | False after it was destroyed |

This script shoots a ball where the camera looks:

```lua
speed = 28
lifetime = 5

local balls = {}

function update(dt)
    if mouse.is_button_pressed("Left") then
        local ball = scene.create("Ball", "Sphere")
        ball.transform.scale = vec3(0.6)
        ball.transform.position = camera.position + camera.forward
        ball:get("Material").color = vec3(0.2, 0.6, 1)
        local body = ball:add("Rigidbody")
        body.mass = 3
        body.velocity = camera.forward * speed
        body.continuous = true
        table.insert(balls, { object = ball, time = lifetime })
    end

    for i = #balls, 1, -1 do
        balls[i].time = balls[i].time - dt
        if balls[i].time < 0 then
            balls[i].object:destroy()
            table.remove(balls, i)
        end
    end
end
```

An object that is destroyed can not be used any more. When you keep one for later, ask
`o:exists()` first.

A new Lua script on an object starts in the next frame. When a script adds another one to its own
object, `add` returns `nil`, because the new one is not there yet.

### Prefabs

A prefab is an object that is saved in a file, with its children, components and scripts. Make one in the
editor, see [Prefabs](editor.md#prefabs), and a script can make copies of it:

```lua
local enemy = scene.spawn("Enemy", vec3(0, 1, 5))    -- Assets/Prefabs/Enemy.prefab
local other = scene.spawn("Prefabs/Enemy.prefab")    -- the same, at 0, 0, 0
enemy.transform.rotation.y = 90
```

A prefab in another folder needs its whole name, such as `"Enemies/Bat.prefab"`. A missing file stops the
script with an error in the Console.

## Physics

| Rigidbody | What it is |
|---|---|
| `mass`, `drag`, `angular_drag` | Numbers |
| `use_gravity`, `is_kinematic`, `continuous` | True or false |
| `velocity`, `angular_velocity` | `vec3` |
| `flat` | True for 2D |
| `add_force(v)`, `add_torque(v)` | A steady push, call it in every `update` |
| `add_impulse(v)`, `add_torque_impulse(v)` | A single hit, such as a jump |

A `Collider` has `shape` (`"Box"`, `"Sphere"`, `"Capsule"`, `"Mesh"`), `center`, `is_trigger`,
`friction`, `bounciness`, and `size`, `radius` or `height` when its shape has them.

```lua
jump = 6

function update(dt)
    local body = object:get("Rigidbody")
    -- straight down, 1.1 far, without this object
    local ground = physics.raycast(transform.position, vec3(0, -1, 0), 1.1, object)
    if body and ground and input.is_key_pressed("Space") then
        body:add_impulse(vec3(0, jump * body.mass, 0))
    end
end
```

`raycast` returns `nil` or a table with `object`, `point`, `normal` and `distance`.
`physics.set_gravity(vec3(0, -3, 0))` changes the gravity, and `physics.gravity()` reads it.

### 2D physics

`Rigidbody2D` and `Collider2D` have a faster world of their own, which only knows x and y. An object
has either these or the 3D ones, and the two kinds never touch each other.

| Name | What it is |
|---|---|
| `Rigidbody2D` | `mass`, `drag`, `angular_drag`, `gravity_scale` (0 floats), `is_kinematic`, `continuous`, `freeze_rotation`, `velocity` (a `vec2`) and `angular_velocity` (a number) |
| Its functions | `add_force(vec2)`, `add_impulse(vec2)`, `add_torque(number)`, `add_torque_impulse(number)` |
| `Collider2D` | `shape` (`"Box"`, `"Circle"`, `"Capsule"`, `"Polygon"`), `center`, `is_trigger`, `one_way`, `friction`, `bounciness` |
| `physics2d` | `raycast(from, direction, distance, ignored)`, `gravity()` and `set_gravity(vec2)` |

```lua
function update(dt)
    local body = object:get("Rigidbody2D")
    local place = vec2(transform.position.x, transform.position.y)
    local ground = physics2d.raycast(place, vec2(0, -1), 0.6, object)
    if body and ground and input.is_key_pressed("Space") then
        body:add_impulse(vec2(0, 6 * body.mass))
    end
end
```

## Materials

The values of a material are the uniforms of its shader:

```lua
function on_collision_enter(other)
    local material = other:get("Material")
    if material then
        material.color = vec3(1, 0, 0)
    end
end
```

`material:set("color", vec3(1, 0, 0))` and `material:get("color")` do the same. When a script sets
`color`, the texture and the colors of the mesh are switched off, so the color shows. Textures can
not be changed from Lua yet.

## Sprites

A `SpriteRender` has `texture`, `color` (`vec4`), `size` (`vec2`), `layer`, `flip_x`, `flip_y`,
`pixel_art`, `columns`, `rows` and `frame`.

```lua
frames_per_second = 8

function update(dt)
    local sprite = object:get("SpriteRender")
    if sprite then
        sprite.frame = time.total() * frames_per_second
    end
end
```

## Game UI

| Component | What it has |
|---|---|
| `RectTransform` | `anchor` such as `"Top Left"`, `"Center"` or `"Stretch"`, `position` and `size` as `vec2`, `grow`, `fit` |
| `UiText` | `text`, `size`, `color` as `vec4`, `align`, `shadow` |
| `UiImage` | `texture`, `color` as `vec4`, `fill` from 0 to 1, `rounding` |
| `UiLayout` | Arranges the elements below it, see **Automatic layout** |

```lua
label = Ref("UiText")

local clicks = 0

function on_click()
    clicks = clicks + 1
    if label then
        label.text = "Clicks: " .. clicks
    end
end
```

### Automatic layout

Add a **UiLayout** to an object, and it arranges the elements below it. They need no positions, and
when you add, hide or remove one, the others move by themselves.

| Field of `UiLayout` | What it does |
|---|---|
| `kind` | `"Row"` next to each other, `"Column"` under each other, or `"Grid"` |
| `columns` | How many are in one row of a Grid |
| `spacing`, `padding` | The space between the elements, and between them and the sides |
| `align` | Along the layout: `"Start"`, `"Center"`, `"End"` or `"Space Between"` |
| `cross_align` | Across it: `"Start"`, `"Center"`, `"End"` or `"Stretch"`, which makes them as big as the layout |

Two fields of `RectTransform` are for this:

- `grow`: the element takes the space that is left in a row or a column. With 2 it gets twice as much
  as one with 1. A health bar beside a name uses it.
- `fit`: a text is as big as its words, and a layout as big as what is in it.

An element with the anchor `Stretch` stays out of the layout and fills it, such as a background.

A menu with a button for each level:

```lua
levels = 3

function start()
    local layout = object:add("UiLayout")
    layout.kind = "Column"
    layout.padding = 20
    layout.cross_align = "Stretch"
    for level = 1, levels do
        local button = scene.create("Level " .. level)
        button.parent = object
        button:add("RectTransform").size = vec2(200, 50)
        button:add("UiImage").color = vec4(0.2, 0.5, 0.9, 1)
        button:add("UiText").text = "Level " .. level
        button:add("UiButton")
    end
end
```

## Camera, light and background

- `camera` is the main camera, a normal object with a `ViewCamera` whose `main` is on. A change here moves
  the object, and moving the object changes it. It has `position`, `rotation`, `projection` (`"Perspective"` or `"Orthographic"`), `size`,
  `fov`, `near`, `far`, `speed`, `sensitivity`, `enabled`, and to read `forward`, `right` and `up`.
- `light` is the sun, an object with a `Lamp` of the kind `"Directional"`. It has `position`,
  `rotation`, `color`, `intensity`, `enabled` and `shadow_strength`: 1 is dark shadows, 0 is none. It
  shines where it looks, or from its place when `from_position` of the lamp is true.
- `global_light` has `color` and `intensity`, and lights everything the same, also in the shadows.
- `object:get("Lamp")` is a light at the place of an object, with `kind` (`"Point"`,
  `"Spot"` or `"Directional"`),
  `color`, `intensity`, `range`, and for a spot `angle`, `softness` and
  `shadow_strength` (0 is no shadows). `object:add("Lamp")` adds
  one. A spot shines forward.
- `effects` changes the finished picture, while **HDR and Glow** is on: `exposure` (1 changes
  nothing), `glow` (0 is none), `glow_threshold` (1 is white) and `soft_highlights`. Give a `Lit`
  material an `emissionStrength` above 1, or a sprite a color above 1, to make it glow.
  `ambient_occlusion` (0 is off, 1 is normal) and `ambient_occlusion_radius` are soft shadows in
  corners. It also has `contrast`, `saturation`, `tint`, `vignette`, `sun_shafts`, `lens_flare`, `speed_blur`,
  `fringe` and `grain`. The [Rust guide](scripting.md#effects) explains them.
- A `ReflectionProbe` gives `Lit` materials near it a reflection of the room: `size`, `intensity`, `blend`,
  `box_projection`, `resolution` and `realtime`. See the [Rust guide](scripting.md#reflection-probes).
- `object:add("ScreenEffect")` draws the material of the object over the whole picture, for clouds and
  haze, with `scale`, `smoothing` and `order`. See the
  [Rust guide](scripting.md#effects-over-the-whole-picture).
- `object:get("MeshRender").cast_shadows = false` turns off the shadow of one object.
- `scene.set_background(vec3(0.1, 0.2, 0.3))` shows a color, and `scene.set_background("Sky")` the
  sky. `scene.set_sky("Skies/Night/")` or `scene.set_sky("Skies/Sunset.jpg")` shows another sky, and
  `scene.set_sky()` the first one. See [which pictures work](scripting.md#the-sky).

Switch off **Free Fly** or set `camera.enabled = false` when your script moves the camera.

```lua
function update(dt)
    local wanted = vec3(transform.position.x, transform.position.y, camera.position.z)
    camera.position = camera.position:lerp(wanted, 1 - math.exp(-5 * dt))
end
```

A lamp that flickers like fire. It adds the lamp when the object has none:

```lua
strength = 1.5

function start()
    object:add("Lamp").color = vec3(1, 0.6, 0.25)
end

function update(dt)
    object:get("Lamp").intensity = strength * (0.85 + 0.15 * math.sin(time.total() * 9))
end
```

### Particles

`object:get("ParticleSystem")` is an effect such as fire, smoke or rain. Add a ready one in the editor
with **GameObject > Effects**, or in a script:

```lua
function on_collision_enter(other)
    local boom = scene.create("Boom")
    boom.transform.position = object.transform.position
    local effect = boom:add("ParticleSystem")
    effect:use_preset("Explosion")
    effect.looping = false
    effect.destroy_on_end = true
end
```

- `effect:play()`, `effect:stop()`, `effect:clear()`, and `effect:emit(20)` makes 20 now.
- `effect:use_preset(name)` changes all values: `"Simple"`, `"Fire"`, `"Smoke"`, `"Sparks"`,
  `"Explosion"` or `"Rain"`.
- `effect.count` and `effect.is_playing` can only be read.
- `start_color`, `end_color` (`vec4`), `start_size` and `end_size` are the first and the last value in the
  life of a particle. The Inspector can have more between them.
- The other names are the ones of the [Rust guide](scripting.md#particles): `rate`, `burst`, `lifetime`,
  `speed`, `size`, `gravity`, `shape` (`"Cone"`, `"Sphere"`, `"Circle"`, `"Box"`), `blend` (`"Normal"`,
  `"Add"`) and so on. Only `local` has another name, `follow`, because Lua uses that word itself.

### Effects with several parts

An `EffectPlayer` plays all objects below it that have an `EffectPart`, each at its own time, such as
a flash, fire and smoke. Make one in the editor with **GameObject > Effects > Big Explosion**, switch off
**Play On Start**, and play a copy of it:

```lua
explosion = Object

function on_collision_enter(other)
    if not explosion then return end
    local boom = explosion:clone()
    boom.transform.position = object.transform.position
    local effect = boom:get("EffectPlayer")
    effect.destroy_on_end = true
    effect:play()
end
```

- `EffectPlayer`: `play()`, `stop()`, `play_on_start`, `looping`, `loop_delay`, `destroy_on_end`, and to
  read `is_playing` and `time`.
- `EffectPart`: `start`, `length`, `fade_in`, `fade_out`, `start_scale` and `end_scale`. The
  [Rust guide](scripting.md#effects-with-several-parts) explains them.

### More cameras and portals

`object:add("ViewCamera")` adds a camera. It looks where the object looks. `target` is `"Screen"`
or `"Texture"`, and it has `projection`, `fov`, `size`, `near` and `far` as the main camera. The other names also work
for `camera`, the main one. `camera.shown = false` takes that one off the screen.

| Name | What it is |
|---|---|
| `area_position`, `area_size` | The lower left corner and the size of its area. The whole screen goes from 0 to 1 |
| `layout` | Sets both: `"Full Screen"`, `"Left Half"`, `"Right Half"`, `"Top Half"`, `"Bottom Half"`, `"Top Left"`, `"Top Right"`, `"Bottom Left"`, `"Bottom Right"` or `"Corner"` |
| `order` | A camera with a higher order is on top |
| `layers` | One bit for each layer that it sees |
| `show_ui`, `ui_scale` | If its area has the game UI, and how big it is. The UI already fits the area |

A split screen: this camera gets the right half and the main camera the left one. It does not see
layer 1, where the UI of the first player can be:

```lua
function start()
    local second = object:add("ViewCamera")
    second.layout = "Right Half"
    second.show_ui = true
    second.layers = ~(1 << 1)
    camera.layout = "Left Half"
end
```

A camera with the target `"Texture"` draws into `camera:` and its name. Materials, sprites and UI images
can show it. Choose it in the Inspector, or write it:

```lua
function start()
    local eye = scene.create("Mirror Eye")
    local view = eye:add("ViewCamera")
    view.target = "Texture"
    view.texture = "Mirror"
    local screen = scene.create("Mirror")
    screen:add("SpriteRender").texture = "camera:Mirror"
end
```

`object:add("Portal").exit = "Other Door"` turns the mesh of the object into a window: you see what is in
front of the object with that name, on its +Z side. It only shows the other side. To send the player
through, your script changes the position.

## Graphics settings

| `graphics` | What it is |
|---|---|
| `quality` | `"Low"`, `"Medium"` or `"High"`. Sets the next six. Reads `"Custom"` for other values |
| `anti_aliasing` | Smooth edges: 0 is off, or 2, 4 or 8 |
| `texture_sharpness` | From 1 (off) to 16 |
| `shadows` | 0 is off, or 1024, 2048 or 4096 for sharper ones |
| `hdr` | True lets light be brighter than white, and bright things glow |
| `ambient_occlusion` | True allows soft shadows in corners |
| `render_scale` | 1 is full size, 0.5 is faster and less sharp. From 0.25 to 2 |
| `shadow_distance` | How far from the camera there are shadows. Less makes them sharper |
| `vsync` | True waits for the screen |
| `fps_limit` | 0 is no limit |
| `card` | `"Automatic"`, `"Power Saving"` or `"Fast"`, for computers with two graphics cards. Works from the next start of the game on |

A button of an options menu:

```lua
label = Ref("UiText")

local names = { "Low", "Medium", "High" }
local index = 3

function on_click()
    index = index % #names + 1
    graphics.quality = names[index]
    if label then
        label.text = "Graphics: " .. graphics.quality
    end
end
```

A finished game keeps what the player chose for the next time. In the editor, **Stop** brings back
the values of **Edit > Graphics Settings**.

## Scenes

`scene.load("level2")` opens `Scenes/level2.scene` after this frame, and `scene.quit()` closes the
game. In the editor, quitting is the same as **Stop**.

**Build Game** packs the Lua files that your scenes and scripts name. Write file names and script
names as texts, so it can find them. `scene.load("level" .. number)` works too.

## Log messages and errors

```lua
function start()
    log("speed is", 5)
    warn("this is yellow")
    log_error("this is red, and the script goes on")
end
```

A mistake in the file shows in the Console with its line. Click it to open the line in Zed. The
old code goes on until you fix it. A mistake while the game plays switches off only that script, and
it goes on when you save a fix.

A script that runs for 3 seconds in one call is stopped, because it is probably in an endless loop.

## Lua or Rust

Both can be in the same scene and on the same object.

- **Lua** for most things: players, enemies, doors, menus.
- **[Rust](scripting.md)** for heavy work, such as moving thousands of objects in every frame.

Good to know:

- When you save a file while the game plays, the variables without `local` keep their values. The
  `local` ones at the top of the file start again.
- There is no `require`. Use `object:get("Name")` to reach another script.
- For autocomplete, install the **Lua** extension in Zed. The names of the engine are in
  `docs/lua/engine.lua`.
