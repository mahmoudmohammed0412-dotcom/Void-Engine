using System;

namespace VOID;

public enum LampKind { Point, Spot, Directional }
public enum EmitShape { Cone, Sphere, Circle, Box }
public enum ParticleBlend { Normal, Add }
public enum ParticlePreset { Simple, Fire, Smoke, Sparks, Explosion, Rain }
public enum Collider2DShape { Box, Circle, Capsule, Polygon }
public enum ColliderShape { Box, Sphere, Capsule, Mesh }
public enum Anchor
{
    TopLeft, Top, TopRight, Left, Center, Right, BottomLeft, Bottom, BottomRight, Stretch,
}

public enum Align { Left, Center, Right }
public enum UiLayoutKind { Row, Column, Grid }
public enum LayoutAlign { Start, Center, End, SpaceBetween }
public enum CrossAlign { Start, Center, End, Stretch }
public enum Projection { Perspective, Orthographic }
public enum ViewTarget { Screen, Texture }
/// <summary>Where a camera shows on the screen. Custom is any other area, and can not be set.</summary>
public enum Layout { FullScreen, LeftHalf, RightHalf, TopHalf, BottomHalf, TopLeft, TopRight, BottomLeft, BottomRight, Corner, Custom }
public enum Quality { Low, Medium, High }
/// <summary>For computers with two graphics cards.</summary>
public enum GraphicsCard { Automatic, PowerSaving, Fast }

/// <summary>Something with values that have a name.</summary>
public abstract class Part
{
    internal virtual string partName => GetType().Name;
    internal virtual EngineObject owner => null;

    /// <summary>For the values without their own property, such as the ones of a shader.</summary>
    public Value Get(string name) => Engine.Call(Function.Get, partName, owner, name);

    public void Set(string name, Value value) =>
        Engine.Call(Function.Set, partName, owner, name, value);

    internal T GetChoice<T>(string name) where T : struct, Enum
    {
        string text = Get(name);
        return Enum.Parse<T>(text.Replace(" ", ""));
    }
}

/// <summary>A part of an object. Behaviour is the one for your scripts.</summary>
public abstract class Component : Part
{
    public EngineObject engineObject { get; internal set; }
    public Transform transform => engineObject.transform;

    internal override EngineObject owner => engineObject;
    internal virtual bool exists => Engine.Call(Function.HasComponent, engineObject, partName);

    public bool enabled
    {
        get => Engine.Call(Function.IsEnabled, engineObject, partName);
        set => Engine.Call(Function.SetEnabled, engineObject, partName, value);
    }

    public T GetComponent<T>() where T : Component => engineObject.GetComponent<T>();

    /// <summary>A component that was removed is the same as null.</summary>
    public static bool operator ==(Component a, Component b)
    {
        if (a is null || !a.exists)
            return b is null || !b.exists;
        return b is not null && a.partName == b.partName && a.engineObject == b.engineObject;
    }

    public static bool operator !=(Component a, Component b) => !(a == b);
    public static implicit operator bool(Component component) => component is not null && component.exists;
    public override bool Equals(object other) => other is Component component && this == component;
    public override int GetHashCode() => HashCode.Combine(engineObject, partName);
}

/// <summary>A script in Rust. Its public fields are here by name.</summary>
public sealed class RustScript : Component
{
    private readonly string name;

    internal RustScript(EngineObject engineObject, string name)
    {
        this.engineObject = engineObject;
        this.name = name;
    }

    internal override string partName => name;
}

/// <summary>Place, rotation in degrees and size.</summary>
public sealed class Transform : Component
{
    public Vector3 position { get => Get("position"); set => Set("position", value); }
    public Vector3 rotation { get => Get("rotation"); set => Set("rotation", value); }
    public Vector3 scale { get => Get("scale"); set => Set("scale", value); }

    /// <summary>The place in the world, also below a parent.</summary>
    public Vector3 worldPosition => Get("world_position");
    public Vector3 forward => Get("forward");
    public Vector3 right => Get("right");
    public Vector3 up => Get("up");

    /// <summary>Turns the front of the object to a place.</summary>
    public void LookAt(Vector3 target) => Engine.Call(Function.LookAt, engineObject, target);
}

public sealed class Mesh : Component
{
}

public sealed class MeshRender : Component
{
    public bool castShadows { get => Get("cast_shadows"); set => Set("cast_shadows", value); }
}

/// <summary>The values of the shader. <c>material.Set("shininess", 0.5f)</c> works for all of them.</summary>
public sealed class Material : Component
{
    public Vector3 color { get => Get("color"); set => Set("color", value); }
}

public sealed class SpriteRender : Component
{
    public string texture { get => Get("texture"); set => Set("texture", value); }
    public Vector4 color { get => Get("color"); set => Set("color", value); }
    public Vector2 size { get => Get("size"); set => Set("size", value); }
    public int layer { get => Get("layer"); set => Set("layer", value); }
    public int columns { get => Get("columns"); set => Set("columns", value); }
    public int rows { get => Get("rows"); set => Set("rows", value); }
    public int frame { get => Get("frame"); set => Set("frame", value); }
    public bool flipX { get => Get("flip_x"); set => Set("flip_x", value); }
    public bool flipY { get => Get("flip_y"); set => Set("flip_y", value); }
    public bool pixelArt { get => Get("pixel_art"); set => Set("pixel_art", value); }
}

public sealed class Lamp : Component
{
    public LampKind kind { get => GetChoice<LampKind>("kind"); set => Set("kind", value.ToString()); }
    public Vector3 color { get => Get("color"); set => Set("color", value); }
    public float intensity { get => Get("intensity"); set => Set("intensity", value); }
    public float range { get => Get("range"); set => Set("range", value); }
    public float angle { get => Get("angle"); set => Set("angle", value); }
    public float softness { get => Get("softness"); set => Set("softness", value); }
    public float shadowStrength { get => Get("shadow_strength"); set => Set("shadow_strength", value); }
    /// <summary>A Directional light shines from its place to the middle of the world, not where it looks.</summary>
    public bool fromPosition { get => Get("from_position"); set => Set("from_position", value); }
}

/// <summary>Throws particles, such as fire and smoke. The values with Random go from 0 to 1.</summary>
public sealed class ParticleSystem : Component
{
    public bool playOnStart { get => Get("play_on_start"); set => Set("play_on_start", value); }
    public bool looping { get => Get("looping"); set => Set("looping", value); }
    public float duration { get => Get("duration"); set => Set("duration", value); }
    /// <summary>New particles in a second.</summary>
    public float rate { get => Get("rate"); set => Set("rate", value); }
    /// <summary>How many appear at once, when it starts and in every round.</summary>
    public int burst { get => Get("burst"); set => Set("burst", value); }
    public int maxParticles { get => Get("max_particles"); set => Set("max_particles", value); }
    /// <summary>Destroys the object after the last particle, for an explosion.</summary>
    public bool destroyOnEnd { get => Get("destroy_on_end"); set => Set("destroy_on_end", value); }
    public EmitShape shape { get => GetChoice<EmitShape>("shape"); set => Set("shape", value.ToString()); }
    public float radius { get => Get("radius"); set => Set("radius", value); }
    /// <summary>How wide a Cone is, in degrees.</summary>
    public float angle { get => Get("angle"); set => Set("angle", value); }
    public Vector3 boxSize { get => Get("box_size"); set => Set("box_size", value); }
    /// <summary>Everything stays in a plane, for 2D.</summary>
    public bool flat { get => Get("flat"); set => Set("flat", value); }
    /// <summary>The particles follow the object.</summary>
    public bool local { get => Get("follow"); set => Set("follow", value); }
    public float lifetime { get => Get("lifetime"); set => Set("lifetime", value); }
    public float lifetimeRandom { get => Get("lifetime_random"); set => Set("lifetime_random", value); }
    public float speed { get => Get("speed"); set => Set("speed", value); }
    public float speedRandom { get => Get("speed_random"); set => Set("speed_random", value); }
    public float size { get => Get("size"); set => Set("size", value); }
    public float sizeRandom { get => Get("size_random"); set => Set("size_random", value); }
    /// <summary>How strong they fall. A negative one rises.</summary>
    public float gravity { get => Get("gravity"); set => Set("gravity", value); }
    public float drag { get => Get("drag"); set => Set("drag", value); }
    public float spin { get => Get("spin"); set => Set("spin", value); }
    public bool randomRotation { get => Get("random_rotation"); set => Set("random_rotation", value); }
    public string texture { get => Get("texture"); set => Set("texture", value); }
    public bool pixelArt { get => Get("pixel_art"); set => Set("pixel_art", value); }
    public int columns { get => Get("columns"); set => Set("columns", value); }
    public int rows { get => Get("rows"); set => Set("rows", value); }
    public bool randomFrame { get => Get("random_frame"); set => Set("random_frame", value); }
    public ParticleBlend blend { get => GetChoice<ParticleBlend>("blend"); set => Set("blend", value.ToString()); }
    public Vector4 color { get => Get("color"); set => Set("color", value); }
    public Vector4 startColor { get => Get("start_color"); set => Set("start_color", value); }
    public Vector4 endColor { get => Get("end_color"); set => Set("end_color", value); }
    public float startSize { get => Get("start_size"); set => Set("start_size", value); }
    public float endSize { get => Get("end_size"); set => Set("end_size", value); }
    /// <summary>More than 1 glows.</summary>
    public float brightness { get => Get("brightness"); set => Set("brightness", value); }
    public float stretch { get => Get("stretch"); set => Set("stretch", value); }
    public int layer { get => Get("layer"); set => Set("layer", value); }
    /// <summary>How many particles there are.</summary>
    public int count => Get("count");
    public bool isPlaying => Get("is_playing");

    public void Play() => Ask("play");
    /// <summary>No new particles. The ones that fly live to their end.</summary>
    public void Stop() => Ask("stop");
    public void Clear() => Ask("clear");
    /// <summary>Throws this many at once, also while the system is stopped.</summary>
    public void Emit(int count) => Ask("emit", count);
    /// <summary>Changes all values to the ones of a ready effect.</summary>
    public void UsePreset(ParticlePreset preset) => Ask("use_preset", preset.ToString());

    private void Ask(string what, Value value = default) =>
        Engine.Call(Function.Particles, engineObject, what, value);
}

/// <summary>Plays a sound file from its object. The main camera hears it.</summary>
public sealed class AudioSource : Component
{
    /// <summary>A file of the Assets folder, such as "Sounds/music.ogg".</summary>
    public string sound { get => Get("sound"); set => Set("sound", value); }
    public bool playOnStart { get => Get("play_on_start"); set => Set("play_on_start", value); }
    public bool looping { get => Get("looping"); set => Set("looping", value); }
    public float volume { get => Get("volume"); set => Set("volume", value); }
    /// <summary>2 is twice as high and twice as fast.</summary>
    public float pitch { get => Get("pitch"); set => Set("pitch", value); }
    /// <summary>It comes from the place of the object. Off, it is equally loud everywhere.</summary>
    public bool in3D { get => Get("in_3d"); set => Set("in_3d", value); }
    /// <summary>Up to here it has its full volume.</summary>
    public float near { get => Get("near"); set => Set("near", value); }
    /// <summary>From here on it is silent.</summary>
    public float far { get => Get("far"); set => Set("far", value); }
    /// <summary>Seconds since the beginning of the file.</summary>
    public float time => Get("time");
    public bool isPlaying => Get("is_playing");

    /// <summary>From the beginning, also while it plays. After Pause it goes on.</summary>
    public void Play() => Engine.Call(Function.Source, engineObject, "play");
    public void Pause() => Engine.Call(Function.Source, engineObject, "pause");
    public void Stop() => Engine.Call(Function.Source, engineObject, "stop");
}

/// <summary>Plays all objects below it that have an EffectPart, each at its own time.</summary>
public sealed class EffectPlayer : Component
{
    public bool playOnStart { get => Get("play_on_start"); set => Set("play_on_start", value); }
    public bool looping { get => Get("looping"); set => Set("looping", value); }
    /// <summary>How many seconds a loop waits before it starts again.</summary>
    public float loopDelay { get => Get("loop_delay"); set => Set("loop_delay", value); }
    /// <summary>Destroys the object after the last part and the last particle.</summary>
    public bool destroyOnEnd { get => Get("destroy_on_end"); set => Set("destroy_on_end", value); }
    /// <summary>Seconds since it started.</summary>
    public float time => Get("time");
    public bool isPlaying => Get("is_playing");

    /// <summary>Starts from the beginning, also while it plays.</summary>
    public void Play() => Engine.Call(Function.Effect, engineObject, "play");
    /// <summary>Ends all parts. The particles that fly live to their end.</summary>
    public void Stop() => Engine.Call(Function.Effect, engineObject, "stop");
}

/// <summary>When an object is there in the effect of an EffectPlayer. All times are in seconds.</summary>
public sealed class EffectPart : Component
{
    public float start { get => Get("start"); set => Set("start", value); }
    public float length { get => Get("length"); set => Set("length", value); }
    /// <summary>For a lamp or a sprite.</summary>
    public float fadeIn { get => Get("fade_in"); set => Set("fade_in", value); }
    public float fadeOut { get => Get("fade_out"); set => Set("fade_out", value); }
    /// <summary>For a mesh or a sprite. 1 is its normal size.</summary>
    public float startScale { get => Get("start_scale"); set => Set("start_scale", value); }
    public float endScale { get => Get("end_scale"); set => Set("end_scale", value); }
}

/// <summary>A camera for the screen, a part of it, or a texture.</summary>
public sealed class ViewCamera : Component
{
    public Projection projection { get => GetChoice<Projection>("projection"); set => Set("projection", value.ToString()); }
    public float fov { get => Get("fov"); set => Set("fov", value); }
    /// <summary>Nothing closer is drawn.</summary>
    public float near { get => Get("near"); set => Set("near", value); }
    /// <summary>Nothing farther away is drawn.</summary>
    public float far { get => Get("far"); set => Set("far", value); }
    public float size { get => Get("size"); set => Set("size", value); }
    public ViewTarget target { get => GetChoice<ViewTarget>("target"); set => Set("target", value.ToString()); }
    public string texture { get => Get("texture"); set => Set("texture", value); }
    public int textureWidth { get => Get("texture_width"); set => Set("texture_width", value); }
    public int textureHeight { get => Get("texture_height"); set => Set("texture_height", value); }
    /// <summary>The class Camera is this one.</summary>
    public bool main { get => Get("main"); set => Set("main", value); }
    /// <summary>The keys and the mouse move the main camera.</summary>
    public bool fly { get => Get("fly"); set => Set("fly", value); }
    public float speed { get => Get("speed"); set => Set("speed", value); }
    public float sensitivity { get => Get("sensitivity"); set => Set("sensitivity", value); }
    public Vector2 areaPosition { get => Get("area_position"); set => Set("area_position", value); }
    public Vector2 areaSize { get => Get("area_size"); set => Set("area_size", value); }
    public Layout layout { get => GetChoice<Layout>("layout"); set => Set("layout", value.ToString()); }
    public int order { get => Get("order"); set => Set("order", value); }
    /// <summary>One bit for each layer, such as <c>1 &lt;&lt; 3</c> for layer 3.</summary>
    public int layers { get => Get("layers"); set => Set("layers", value); }
    public bool showUi { get => Get("show_ui"); set => Set("show_ui", value); }
    public float uiScale { get => Get("ui_scale"); set => Set("ui_scale", value); }
}

/// <summary>The mesh of its object shows what is in front of another object.</summary>
public sealed class Portal : Component
{
    /// <summary>The name of the other object.</summary>
    public string exit { get => Get("exit"); set => Set("exit", value); }
}

/// <summary>Draws the material of its object over the whole picture, for clouds and haze.</summary>
public sealed class ScreenEffect : Component
{
    /// <summary>1 is full size, 0.5 is four times faster and less sharp.</summary>
    public float scale { get => Get("scale"); set => Set("scale", value); }
    /// <summary>How much of the last picture stays, from 0 to 0.98.</summary>
    public float smoothing { get => Get("smoothing"); set => Set("smoothing", value); }
    /// <summary>A higher one is on top.</summary>
    public int order { get => Get("order"); set => Set("order", value); }
}

/// <summary>The shiny things in its box reflect what is around its object, not only the sky.</summary>
public sealed class ReflectionProbe : Component
{
    public Vector3 size { get => Get("size"); set => Set("size", value); }
    /// <summary>1 changes nothing.</summary>
    public float intensity { get => Get("intensity"); set => Set("intensity", value); }
    /// <summary>How soft it changes to the sky at the sides, from 0 to 1.</summary>
    public float blend { get => Get("blend"); set => Set("blend", value); }
    /// <summary>The sides of the box are the walls of a room.</summary>
    public bool boxProjection { get => Get("box_projection"); set => Set("box_projection", value); }
    /// <summary>64, 128, 256, 512 or 1024 pixels for each side of the picture.</summary>
    public int resolution { get => Get("resolution"); set => Set("resolution", value); }
    /// <summary>Takes the picture again and again, for things that move.</summary>
    public bool realtime { get => Get("realtime"); set => Set("realtime", value); }
}

public sealed class Rigidbody : Component
{
    public float mass { get => Get("mass"); set => Set("mass", value); }
    public float drag { get => Get("drag"); set => Set("drag", value); }
    public float angularDrag { get => Get("angular_drag"); set => Set("angular_drag", value); }
    public bool useGravity { get => Get("use_gravity"); set => Set("use_gravity", value); }
    public bool isKinematic { get => Get("is_kinematic"); set => Set("is_kinematic", value); }
    public bool continuous { get => Get("continuous"); set => Set("continuous", value); }
    public bool flat { get => Get("flat"); set => Set("flat", value); }
    public Vector3 velocity { get => Get("velocity"); set => Set("velocity", value); }
    public Vector3 angularVelocity { get => Get("angular_velocity"); set => Set("angular_velocity", value); }

    /// <summary>Pushes for the time of this frame, for example an engine.</summary>
    public void AddForce(Vector3 force) => Push("force", force);
    /// <summary>One push, for example a jump.</summary>
    public void AddImpulse(Vector3 impulse) => Push("impulse", impulse);
    public void AddTorque(Vector3 torque) => Push("torque", torque);
    public void AddTorqueImpulse(Vector3 torque) => Push("torque_impulse", torque);

    private void Push(string how, Vector3 force) =>
        Engine.Call(Function.Push, engineObject, how, force);
}

public sealed class Collider : Component
{
    public ColliderShape shape { get => GetChoice<ColliderShape>("shape"); set => Set("shape", value.ToString()); }
    public Vector3 center { get => Get("center"); set => Set("center", value); }
    public bool isTrigger { get => Get("is_trigger"); set => Set("is_trigger", value); }
    public float friction { get => Get("friction"); set => Set("friction", value); }
    public float bounciness { get => Get("bounciness"); set => Set("bounciness", value); }

    /// <summary>Only a Box has it.</summary>
    public Vector3 size { get => Get("size"); set => Set("size", value); }
    /// <summary>Only a Sphere and a Capsule have it.</summary>
    public float radius { get => Get("radius"); set => Set("radius", value); }
    /// <summary>Only a Capsule has it.</summary>
    public float height { get => Get("height"); set => Set("height", value); }
}

/// <summary>Moves an object in the 2D physics. It only touches objects with a Collider2D.</summary>
public sealed class Rigidbody2D : Component
{
    public float mass { get => Get("mass"); set => Set("mass", value); }
    public float drag { get => Get("drag"); set => Set("drag", value); }
    public float angularDrag { get => Get("angular_drag"); set => Set("angular_drag", value); }
    /// <summary>0 floats, 2 falls twice as fast.</summary>
    public float gravityScale { get => Get("gravity_scale"); set => Set("gravity_scale", value); }
    public bool isKinematic { get => Get("is_kinematic"); set => Set("is_kinematic", value); }
    public bool continuous { get => Get("continuous"); set => Set("continuous", value); }
    public bool freezeRotation { get => Get("freeze_rotation"); set => Set("freeze_rotation", value); }
    public Vector2 velocity { get => Get("velocity"); set => Set("velocity", value); }
    /// <summary>Radians per second, against the clock.</summary>
    public float angularVelocity { get => Get("angular_velocity"); set => Set("angular_velocity", value); }

    /// <summary>Pushes for the time of this frame, for example an engine.</summary>
    public void AddForce(Vector2 force) => Engine.Call(Function.Push, engineObject, "force", force);
    /// <summary>One push, for example a jump.</summary>
    public void AddImpulse(Vector2 impulse) => Engine.Call(Function.Push, engineObject, "impulse", impulse);
    public void AddTorque(float torque) => Engine.Call(Function.Push, engineObject, "torque", torque);
    public void AddTorqueImpulse(float torque) => Engine.Call(Function.Push, engineObject, "torque_impulse", torque);
}

public sealed class Collider2D : Component
{
    public Collider2DShape shape { get => GetChoice<Collider2DShape>("shape"); set => Set("shape", value.ToString()); }
    public Vector2 center { get => Get("center"); set => Set("center", value); }
    public bool isTrigger { get => Get("is_trigger"); set => Set("is_trigger", value); }
    /// <summary>Others only land on its upper side, and pass through from below.</summary>
    public bool oneWay { get => Get("one_way"); set => Set("one_way", value); }
    public float friction { get => Get("friction"); set => Set("friction", value); }
    public float bounciness { get => Get("bounciness"); set => Set("bounciness", value); }

    /// <summary>Only a Box has it.</summary>
    public Vector2 size { get => Get("size"); set => Set("size", value); }
    /// <summary>Only a Circle and a Capsule have it.</summary>
    public float radius { get => Get("radius"); set => Set("radius", value); }
    /// <summary>Only a Capsule has it.</summary>
    public float height { get => Get("height"); set => Set("height", value); }
}

public sealed class RectTransform : Component
{
    public Anchor anchor { get => GetChoice<Anchor>("anchor"); set => Set("anchor", value.ToString()); }
    public Vector2 position { get => Get("position"); set => Set("position", value); }
    public Vector2 size { get => Get("size"); set => Set("size", value); }
    /// <summary>Its part of the free space in a row or a column. 0 keeps the size.</summary>
    public float grow { get => Get("grow"); set => Set("grow", value); }
    /// <summary>As big as its text, or as what its UiLayout arranges.</summary>
    public bool fit { get => Get("fit"); set => Set("fit", value); }
}

/// <summary>Arranges the elements below this object. One with the anchor Stretch stays out of it.</summary>
public sealed class UiLayout : Component
{
    public UiLayoutKind kind { get => GetChoice<UiLayoutKind>("kind"); set => Set("kind", value.ToString()); }
    /// <summary>Only a Grid uses it.</summary>
    public int columns { get => Get("columns"); set => Set("columns", value); }
    public float spacing { get => Get("spacing"); set => Set("spacing", value); }
    public float padding { get => Get("padding"); set => Set("padding", value); }
    public LayoutAlign align { get => GetChoice<LayoutAlign>("align"); set => Set("align", value.ToString()); }
    public CrossAlign crossAlign { get => GetChoice<CrossAlign>("cross_align"); set => Set("cross_align", value.ToString()); }
}

public sealed class UiText : Component
{
    public string text { get => Get("text"); set => Set("text", value); }
    public float size { get => Get("size"); set => Set("size", value); }
    public Vector4 color { get => Get("color"); set => Set("color", value); }
    public Align align { get => GetChoice<Align>("align"); set => Set("align", value.ToString()); }
    public bool shadow { get => Get("shadow"); set => Set("shadow", value); }
}

public sealed class UiImage : Component
{
    public string texture { get => Get("texture"); set => Set("texture", value); }
    public Vector4 color { get => Get("color"); set => Set("color", value); }
    public float fill { get => Get("fill"); set => Set("fill", value); }
    public float rounding { get => Get("rounding"); set => Set("rounding", value); }
}

/// <summary>Calls <c>OnClick()</c> of the scripts on the same object.</summary>
public sealed class UiButton : Component
{
    /// <summary>The arrow keys and gamepads can select it. Switch it off for a button that shows
    /// while the player moves with them.</summary>
    public bool navigation { get => Get("navigation"); set => Set("navigation", value); }
}
