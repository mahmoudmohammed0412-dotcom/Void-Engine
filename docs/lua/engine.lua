---@meta
-- For autocomplete in Zed, with its Lua extension. The engine does not read this file.

---@class vector
---@field x number
---@field y number
---@field z number
---@field w number
---@field r number
---@field g number
---@field b number
---@field a number
---@operator add(vector): vector
---@operator sub(vector): vector
---@operator mul(vector|number): vector
---@operator div(vector|number): vector
---@operator unm: vector
local vector = {}
---@return number
function vector:length() end
---The same direction with length 1
---@return vector
function vector:normalize() end
---@param other vector
---@return number
function vector:dot(other) end
---@param other vector
---@return vector
function vector:cross(other) end
---@param other vector
---@return number
function vector:distance(other) end
---Something between the two: 0 is this one, 1 is the other one
---@param other vector
---@param part number
---@return vector
function vector:lerp(other, part) end
---@return vector
function vector:copy() end

---@param x? number
---@param y? number
---@return vector
function vec2(x, y) end
---@param x? number
---@param y? number
---@param z? number
---@return vector
function vec3(x, y, z) end
---@param x? number
---@param y? number
---@param z? number
---@param w? number
---@return vector
function vec4(x, y, z, w) end

---@class Component
local Component = {}
---@param name string
function Component:get(name) end
---@param name string
---@param value any
function Component:set(name, value) end

---@class Transform: Component
---@field position vector relative to the parent
---@field rotation vector in degrees
---@field scale vector
---@field forward vector where the object looks, read only
---@field right vector read only
---@field up vector read only
---@field world_position vector read only
local Transform = {}
---@param target vector
function Transform:look_at(target) end

---@class Rigidbody: Component
---@field mass number
---@field drag number
---@field angular_drag number
---@field use_gravity boolean
---@field is_kinematic boolean
---@field continuous boolean
---@field velocity vector
---@field angular_velocity vector radians per second
---@field flat boolean for 2D
local Rigidbody = {}
---A steady push, call it in every update
---@param force vector
function Rigidbody:add_force(force) end
---A single hit, such as a jump
---@param impulse vector
function Rigidbody:add_impulse(impulse) end
---@param torque vector
function Rigidbody:add_torque(torque) end
---@param impulse vector
function Rigidbody:add_torque_impulse(impulse) end

---@class Collider: Component
---@field shape "Box"|"Sphere"|"Capsule"|"Mesh"
---@field center vector
---@field size vector only of a Box
---@field radius number only of a Sphere or a Capsule
---@field height number only of a Capsule
---@field is_trigger boolean
---@field friction number
---@field bounciness number

---Moves an object in the 2D physics. It only touches objects with a Collider2D
---@class Rigidbody2D: Component
---@field mass number
---@field drag number
---@field angular_drag number
---@field gravity_scale number 0 floats, 2 falls twice as fast
---@field is_kinematic boolean
---@field continuous boolean
---@field freeze_rotation boolean
---@field velocity vector a vec2
---@field angular_velocity number radians per second
local Rigidbody2D = {}
---A steady push, call it in every update
---@param force vector a vec2
function Rigidbody2D:add_force(force) end
---A single hit, such as a jump
---@param impulse vector a vec2
function Rigidbody2D:add_impulse(impulse) end
---@param torque number
function Rigidbody2D:add_torque(torque) end
---@param impulse number
function Rigidbody2D:add_torque_impulse(impulse) end

---@class Collider2D: Component
---@field shape "Box"|"Circle"|"Capsule"|"Polygon"
---@field center vector a vec2
---@field size vector a vec2, only of a Box
---@field radius number only of a Circle or a Capsule
---@field height number only of a Capsule
---@field is_trigger boolean
---@field one_way boolean others only land on its upper side
---@field friction number
---@field bounciness number

---@class SpriteRender: Component
---@field texture string?
---@field color vector vec4
---@field size vector vec2
---@field layer integer
---@field flip_x boolean
---@field flip_y boolean
---@field pixel_art boolean
---@field columns integer
---@field rows integer
---@field frame integer

---@class Lamp: Component
---@field kind "Point"|"Spot"|"Directional"
---@field color vector
---@field intensity number
---@field range number
---@field angle number only of a Spot, in degrees
---@field softness number only of a Spot, from 0 to 1
---@field shadow_strength number not of a Point, 0 is no shadows
---@field from_position boolean a Directional light shines from its place, not where it looks

---@class ParticleSystem: Component
---@field play_on_start boolean
---@field looping boolean
---@field duration number
---@field rate number new ones in a second
---@field burst integer how many at once in every round
---@field max_particles integer
---@field destroy_on_end boolean
---@field shape "Cone"|"Sphere"|"Circle"|"Box"
---@field radius number
---@field angle number only of a Cone, in degrees
---@field box_size vector
---@field flat boolean
---@field follow boolean the particles follow the object
---@field lifetime number
---@field lifetime_random number from 0 to 1
---@field speed number
---@field speed_random number
---@field size number
---@field size_random number
---@field gravity number
---@field drag number
---@field spin number
---@field random_rotation boolean
---@field texture string?
---@field pixel_art boolean
---@field columns integer
---@field rows integer
---@field random_frame boolean
---@field blend "Normal"|"Add"
---@field color vector vec4
---@field start_color vector vec4
---@field end_color vector vec4
---@field start_size number
---@field end_size number
---@field brightness number
---@field stretch number
---@field layer integer
---@field count integer read only
---@field is_playing boolean read only
local ParticleSystemClass = {}
function ParticleSystemClass:play() end
function ParticleSystemClass:stop() end
function ParticleSystemClass:clear() end
---@param count integer
function ParticleSystemClass:emit(count) end
---@param name "Simple"|"Fire"|"Smoke"|"Sparks"|"Explosion"|"Rain"
function ParticleSystemClass:use_preset(name) end

---@class AudioSource: Component
---@field sound string? a file such as "Sounds/music.ogg"
---@field play_on_start boolean
---@field looping boolean
---@field volume number
---@field pitch number 2 is twice as high and twice as fast
---@field in_3d boolean it comes from the place of the object
---@field near number up to here it has its full volume
---@field far number from here on it is silent
---@field time number read only
---@field is_playing boolean read only
local AudioSourceClass = {}
---From the beginning, or it goes on after pause
function AudioSourceClass:play() end
function AudioSourceClass:pause() end
function AudioSourceClass:stop() end

---@class EffectPlayer: Component
---@field play_on_start boolean
---@field looping boolean
---@field loop_delay number how many seconds a loop waits
---@field destroy_on_end boolean
---@field time number read only
---@field is_playing boolean read only
local EffectPlayerClass = {}
function EffectPlayerClass:play() end
function EffectPlayerClass:stop() end

---@class EffectPart: Component
---@field start number in seconds
---@field length number
---@field fade_in number of a lamp or a sprite
---@field fade_out number
---@field start_scale number of a mesh or a sprite
---@field end_scale number

---Draws the material of its object over the whole picture
---@class ReflectionProbe: Component
---@field size vector the box in which it works
---@field intensity number 1 changes nothing
---@field blend number how soft it changes to the sky at the sides, from 0 to 1
---@field box_projection boolean the sides of the box are the walls of a room
---@field resolution integer 64, 128, 256, 512 or 1024
---@field realtime boolean takes the picture again and again, for things that move

---@class ScreenEffect: Component
---@field scale number 1 is full size, 0.5 is four times faster
---@field smoothing number how much of the last picture stays, 0 to 0.98
---@field order integer a higher one is on top

---@class ViewCamera: Component
---@field projection "Perspective"|"Orthographic"
---@field fov number
---@field size number
---@field near number nothing closer is drawn
---@field far number nothing farther away is drawn
---@field target "Screen"|"Texture"
---@field texture string the name in the key "camera:name"
---@field texture_width integer
---@field texture_height integer
---@field main boolean `camera` is this one
---@field fly boolean the keys and the mouse move the main camera
---@field speed number
---@field sensitivity number
---@field area_position vector vec2, the lower left corner. The screen goes from 0 to 1
---@field area_size vector vec2
---@field layout string "Full Screen", "Left Half", "Top Right", "Corner"...
---@field order integer a higher one is on top
---@field layers integer one bit for each layer, such as 1 << 3
---@field show_ui boolean
---@field ui_scale number

---@class Portal: Component
---@field exit string the name of the other object

---@class RectTransform: Component
---@field anchor string "Top Left", "Center", "Stretch"...
---@field position vector vec2
---@field size vector vec2
---@field grow number its part of the free space in a row or a column
---@field fit boolean as big as its text, or as what its UiLayout arranges

---@class UiLayout: Component
---@field kind "Row"|"Column"|"Grid"
---@field columns integer only a Grid uses it
---@field spacing number
---@field padding number
---@field align "Start"|"Center"|"End"|"Space Between"
---@field cross_align "Start"|"Center"|"End"|"Stretch"

---@class UiText: Component
---@field text string
---@field size number
---@field color vector vec4
---@field align "Left"|"Center"|"Right"
---@field shadow boolean

---@class UiImage: Component
---@field texture string?
---@field color vector vec4
---@field fill number from 0 to 1
---@field rounding number

---@class UiButton: Component
---@field navigation boolean the arrow keys and gamepads can select it

---@class Object
---@field id integer read only
---@field name string
---@field active boolean
---@field layer integer from 0 to 15
---@field parent Object?
---@field transform Transform read only
local ObjectClass = {}
---A component or another script, or nil
---@overload fun(self, name: "Transform"): Transform
---@overload fun(self, name: "Rigidbody"): Rigidbody?
---@overload fun(self, name: "Collider"): Collider?
---@overload fun(self, name: "Rigidbody2D"): Rigidbody2D?
---@overload fun(self, name: "Collider2D"): Collider2D?
---@overload fun(self, name: "SpriteRender"): SpriteRender?
---@overload fun(self, name: "Lamp"): Lamp?
---@overload fun(self, name: "ParticleSystem"): ParticleSystem?
---@overload fun(self, name: "AudioSource"): AudioSource?
---@overload fun(self, name: "UiButton"): UiButton?
---@overload fun(self, name: "EffectPlayer"): EffectPlayer?
---@overload fun(self, name: "EffectPart"): EffectPart?
---@overload fun(self, name: "ViewCamera"): ViewCamera?
---@overload fun(self, name: "Portal"): Portal?
---@overload fun(self, name: "RectTransform"): RectTransform?
---@overload fun(self, name: "UiLayout"): UiLayout?
---@overload fun(self, name: "ScreenEffect"): ScreenEffect?
---@overload fun(self, name: "ReflectionProbe"): ReflectionProbe?
---@overload fun(self, name: "UiText"): UiText?
---@overload fun(self, name: "UiImage"): UiImage?
---@param name string
---@return any
function ObjectClass:get(name) end
---Adds a component or a Lua script, and returns it
---@param name string
---@return any
function ObjectClass:add(name) end
---@param name string
function ObjectClass:remove(name) end
---@param name string
---@param enabled boolean
function ObjectClass:set_enabled(name, enabled) end
---False after it was destroyed
---@return boolean
function ObjectClass:exists() end
---Also destroys its children
function ObjectClass:destroy() end
---@return Object[]
function ObjectClass:children() end
---@param name? string
---@return Object
function ObjectClass:clone(name) end

---The object of this script
---@type Object
object = nil
---@type Transform
transform = nil

---A field for an object: `target = Object`
---@type Object
Object = nil
---A field for a component or a script: `body = Ref("Rigidbody")`
---@param name string
---@return any
function Ref(name) end

---@class Camera: Component
---@field position vector
---@field rotation vector
---@field projection "Perspective"|"Orthographic"
---@field size number
---@field fov number
---@field near number nothing closer is drawn
---@field far number nothing farther away is drawn
---@field speed number
---@field sensitivity number
---@field enabled boolean
---@field shown boolean false when it has no place on the screen
---@field area_position vector vec2, the lower left corner. The screen goes from 0 to 1
---@field area_size vector vec2
---@field layout string "Full Screen", "Left Half", "Top Right", "Corner"...
---@field order integer a higher one is on top
---@field layers integer one bit for each layer, such as 1 << 3
---@field show_ui boolean
---@field ui_scale number
---@field forward vector read only
---@field right vector read only
---@field up vector read only
---@type Camera
camera = nil

---@class Light: Component
---@field position vector
---@field rotation vector
---@field color vector
---@field intensity number
---@field enabled boolean
---@field shadow_strength number 0 is none, 1 is dark
---@type Light
light = nil

---The light that is everywhere in the world, also in the shadows
---@class GlobalLight: Component
---@field color vector
---@field intensity number 0 is none
---@type GlobalLight
global_light = nil

---@class Effects: Component
---@field exposure number 1 changes nothing
---@field glow number 0 is none
---@field glow_threshold number how bright a thing must be to glow, 1 is white
---@field soft_highlights boolean false keeps the exact colors
---@field contrast number 1 changes nothing
---@field saturation number 1 changes nothing, 0 is gray
---@field tint vector all colors are multiplied by it
---@field vignette number darker corners, 0 is none
---@field sun_shafts number rays around the sun, 0 is none
---@field lens_flare number 0 is none
---@field speed_blur number blurs the sides, 0 is none
---@field fringe number colored edges, 0 is none
---@field grain number the noise of film, 0 is none
---@field ambient_occlusion number darker corners and places under things, 0 is none, 1 is natural
---@field ambient_occlusion_radius number how far away a thing can be to make a place darker
---@type Effects
effects = nil

---@class Graphics: Component
---@field quality "Low"|"Medium"|"High"|"Custom"
---@field anti_aliasing integer 0 is off, or 2, 4, 8
---@field texture_sharpness integer from 1 (off) to 16
---@field shadows integer 0 is off, or 1024, 2048, 4096
---@field shadow_distance number how far from the camera
---@field hdr boolean brighter than white, and glow
---@field render_scale number 1 is full size
---@field ambient_occlusion boolean darker corners, where the scene has them
---@field vsync boolean
---@field fps_limit integer 0 is no limit
---@field card "Automatic"|"Power Saving"|"Fast" from the next start of the game on
---@type Graphics
graphics = nil

input = {}
---True as long as the key is held
---@param key string "W", "Space", "Left", "LeftShift", "1"...
---@return boolean
function input.is_key_down(key) end
---True only in the frame when it goes down
---@param key string
---@return boolean
function input.is_key_pressed(key) end
---@param key string
---@return boolean
function input.is_key_released(key) end
---@return boolean
function input.is_any_key_pressed() end

mouse = {}
---@param button "Left"|"Right"|"Middle"
---@return boolean
function mouse.is_button_down(button) end
---@param button "Left"|"Right"|"Middle"
---@return boolean
function mouse.is_button_pressed(button) end
---@param button "Left"|"Right"|"Middle"
---@return boolean
function mouse.is_button_released(button) end
---@return number
function mouse.x() end
---@return number
function mouse.y() end
---@return number
function mouse.delta_x() end
---@return number
function mouse.delta_y() end
function mouse.show_cursor() end
function mouse.hide_cursor() end
---@return boolean
function mouse.is_cursor_visible() end

---@alias GamepadButton "A"|"B"|"X"|"Y"|"LeftBumper"|"RightBumper"|"Back"|"Start"|"Guide"|"LeftStick"|"RightStick"|"DpadUp"|"DpadRight"|"DpadDown"|"DpadLeft"

---The player is a number from 1 to 4. Without it, it is 1
gamepad = {}
---@param button GamepadButton
---@param player integer?
---@return boolean
function gamepad.is_button_down(button, player) end
---@param button GamepadButton
---@param player integer?
---@return boolean
function gamepad.is_button_pressed(button, player) end
---@param button GamepadButton
---@param player integer?
---@return boolean
function gamepad.is_button_released(button, player) end
---@param player integer?
---@return boolean
function gamepad.is_connected(player) end
---@param player integer?
---@return string
function gamepad.name(player) end
---x is 1 at the right and y is 1 at the top
---@param player integer?
---@return vector vec2
function gamepad.left_stick(player) end
---@param player integer?
---@return vector vec2
function gamepad.right_stick(player) end
---From 0 to 1
---@param player integer?
---@return number
function gamepad.left_trigger(player) end
---@param player integer?
---@return number
function gamepad.right_trigger(player) end
---How many are connected
---@return integer
function gamepad.count() end
---How far a stick must move until it counts, 0.15 at first
---@param dead_zone number
function gamepad.set_dead_zone(dead_zone) end
---Shakes it. A new one replaces the last one.
---@param strong number the slow, heavy motor, from 0 to 1
---@param weak number the fast, light motor, from 0 to 1
---@param seconds number
---@param player? integer
function gamepad.vibrate(strong, weak, seconds, player) end
---@param player? integer
function gamepad.stop_vibration(player) end
---@param player? integer
---@return boolean
function gamepad.can_vibrate(player) end
---How strong every vibration is, from 0 to 1
---@param strength number
function gamepad.set_vibration(strength) end
---@return number
function gamepad.vibration() end

---@class NetworkEvent
---@field kind "joined"|"left"|"message"|"closed"
---@field player integer who joined, left or sent it
---@field text string the message, or why the connection closed

network = {}
---Opens a game for others. This player is number 1
---@param port integer
---@param players integer? how many can play, 8 without it
---@return boolean? opened
---@return string? reason why it did not work
function network.host(port, players) end
---Starts to connect. Then the state is "joined", or there is a "closed" event
---@param address string such as "192.168.1.5"
---@param port integer
function network.join(address, port) end
---Leaves the game. The host ends it for everybody
function network.stop() end
---@return "off"|"joining"|"hosting"|"joined"
function network.state() end
---@return boolean
function network.is_host() end
---The number of this player, 0 without a connection
---@return integer
function network.id() end
---The numbers of all players, also of this one
---@return integer[]
function network.players() end
---The addresses of this computer that others can join
---@return string[]
function network.addresses() end
---Always arrives, and in the right order
---@param text string
---@param player integer? without it, it is for all the others
function network.send(text, player) end
---Faster, but some get lost. For what comes again soon, such as the place of a player
---@param text string
---@param player integer? without it, it is for all the others
function network.send_fast(text, player) end
---The next thing that happened. Call it until it returns nil
---@return NetworkEvent?
function network.receive() end

audio = {}
---Plays a file once
---@param sound string such as "Sounds/jump.wav"
---@param volume number?
---@param pitch number?
function audio.play(sound, volume, pitch) end
---From a place in the scene, silent after 50 units
---@param sound string
---@param place vector vec3
---@param volume number?
---@param pitch number?
function audio.play_at(sound, place, volume, pitch) end
---Of everything, from 0 to 1
---@return number
function audio.volume() end
---@param volume number
function audio.set_volume(volume) end

time = {}
---Seconds since the last frame
---@return number
function time.delta() end
---Seconds since the start, without the pauses
---@return number
function time.total() end
---Like delta, but it also goes on in a pause
---@return number
function time.real_delta() end
---How fast the game runs
---@return number
function time.scale() end
---0 is a pause, 0.5 is slow motion
---@param scale number
function time.set_scale(scale) end

scene = {}
---@param name string
---@return Object?
function scene.find(name) end
---@param name string
---@param shape? "Cube"|"Sphere"|"Capsule"|"Plane"
---@return Object
function scene.create(name, shape) end
---A copy of a prefab, such as "Enemy" for Prefabs/Enemy.prefab
---@param prefab string
---@param position vector? a vec3
---@return Object
function scene.spawn(prefab, position) end
---@return Object[]
function scene.objects() end
---The button that Enter and A of a gamepad click, nil while the player uses the mouse
---@return Object?
function scene.selected_button() end
---Selects a button, such as the first one of a menu
---@param button Object?
function scene.select_button(button) end
---Opens another scene after this frame
---@param name string
function scene.load(name) end
function scene.quit() end
---@param background "Sky"|vector
function scene.set_background(background) end
---Shows another sky: a folder with six pictures such as "Skies/Night/", or one picture. Nothing is the
---first sky
---@param sky? string
function scene.set_sky(sky) end
---The name of the sky, "" is the first one
---@return string
function scene.sky() end

physics = {}
---@param origin vector
---@param direction vector
---@param distance? number
---@param ignore? Object
---@return {object: Object, point: vector, normal: vector, distance: number}?
function physics.raycast(origin, direction, distance, ignore) end
---@return vector
function physics.gravity() end
---@param gravity vector
function physics.set_gravity(gravity) end

---The world of Rigidbody2D and Collider2D. It never touches the 3D physics
physics2d = {}
---@param origin vector a vec2
---@param direction vector a vec2
---@param distance? number
---@param ignore? Object
---@return {object: Object, point: vector, normal: vector, distance: number}?
function physics2d.raycast(origin, direction, distance, ignore) end
---@return vector
function physics2d.gravity() end
---@param gravity vector a vec2
function physics2d.set_gravity(gravity) end

---White in the Console
function log(...) end
---Yellow in the Console
function warn(...) end
---Red in the Console, and the script goes on
function log_error(...) end
