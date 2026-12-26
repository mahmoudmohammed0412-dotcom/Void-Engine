using System.Runtime.CompilerServices;

namespace VOID;

internal sealed class NamedPart : Part
{
    private readonly string name;

    public NamedPart(string name)
    {
        this.name = name;
    }

    internal override string partName => name;
}

public static class Input
{
    /// <summary>True as long as the key is down.</summary>
    public static bool IsKeyDown(KeyCode key) => Engine.Call(Function.Key, 0, (int)key);
    /// <summary>True only in the frame when the key goes down.</summary>
    public static bool IsKeyPressed(KeyCode key) => Engine.Call(Function.Key, 1, (int)key);
    /// <summary>True only in the frame when the key goes up.</summary>
    public static bool IsKeyReleased(KeyCode key) => Engine.Call(Function.Key, 2, (int)key);
    public static bool IsAnyKeyPressed() => Engine.Call(Function.AnyKey);
}

public enum MouseCode { Left, Right, Middle }

public static class Mouse
{
    public static bool IsButtonDown(MouseCode button) => Engine.Call(Function.MouseButton, 0, (int)button);
    public static bool IsButtonPressed(MouseCode button) => Engine.Call(Function.MouseButton, 1, (int)button);
    public static bool IsButtonReleased(MouseCode button) => Engine.Call(Function.MouseButton, 2, (int)button);

    public static Vector2 position => Engine.Call(Function.MousePlace, 0);
    /// <summary>How far the mouse moved since the last frame.</summary>
    public static Vector2 delta => Engine.Call(Function.MousePlace, 1);

    public static bool isCursorVisible
    {
        get => Engine.Call(Function.IsCursorVisible);
        set => Engine.Call(Function.ShowCursor, value);
    }
}

public static class Time
{
    /// <summary>The time since the last frame, in seconds.</summary>
    public static float deltaTime => Engine.Call(Function.DeltaTime);
    /// <summary>The time since the program started, in seconds.</summary>
    public static float time => Engine.Call(Function.TotalTime);
}

public enum Shape { Cube, Sphere, Capsule, Plane }

public static class Scene
{
    /// <summary>The object with this name, or null.</summary>
    public static EngineObject Find(string name) => Engine.Call(Function.Find, name);

    /// <summary>A new empty object.</summary>
    public static EngineObject Create(string name) => Engine.Call(Function.Create, name, default(Value));

    /// <summary>A new object that you can see, with a Collider.</summary>
    public static EngineObject Create(string name, Shape shape) =>
        Engine.Call(Function.Create, name, shape.ToString());

    public static EngineObject[] objects => Engine.CallObjects(Function.Objects);

    /// <summary>Opens another scene after this frame, such as "menu".</summary>
    public static void Load(string name) => Engine.Call(Function.LoadScene, name);

    /// <summary>Closes the game. In the editor it is the same as Stop.</summary>
    public static void Quit() => Engine.Call(Function.Quit);

    public static void SetBackground(Vector3 color) => Engine.Call(Function.SetBackground, color);
    public static void SetSky() => Engine.Call(Function.SetBackground, "Sky");
}

public struct RaycastHit
{
    public EngineObject engineObject;
    public Vector3 point;
    public Vector3 normal;
    public float distance;
}

public static class Physics
{
    private static readonly NamedPart part = new("physics");

    public static Vector3 gravity { get => part.Get("gravity"); set => part.Set("gravity", value); }

    /// <summary>Finds the first Collider on a line. <c>ignore</c> is often the own object.</summary>
    public static bool Raycast(
        Vector3 origin,
        Vector3 direction,
        out RaycastHit hit,
        float distance = 1000,
        EngineObject ignore = null)
    {
        Value[] values = Engine.CallMany(Function.Raycast, origin, direction, distance, ignore);
        hit = default;
        if (values[0].isNone)
            return false;
        hit = new RaycastHit
        {
            engineObject = values[0],
            point = values[1],
            normal = values[2],
            distance = values[3],
        };
        return true;
    }
}

public struct RaycastHit2D
{
    public EngineObject engineObject;
    public Vector2 point;
    public Vector2 normal;
    public float distance;
}

/// <summary>The world of Rigidbody2D and Collider2D. It never touches the 3D physics.</summary>
public static class Physics2D
{
    private static readonly NamedPart part = new("physics2d");

    public static Vector2 gravity { get => part.Get("gravity"); set => part.Set("gravity", value); }

    /// <summary>Finds the first Collider2D on a line. <c>ignore</c> is often the own object.</summary>
    public static bool Raycast(
        Vector2 origin,
        Vector2 direction,
        out RaycastHit2D hit,
        float distance = 1000,
        EngineObject ignore = null)
    {
        Value[] values = Engine.CallMany(Function.Raycast2D, origin, direction, distance, ignore);
        hit = default;
        if (values[0].isNone)
            return false;
        hit = new RaycastHit2D
        {
            engineObject = values[0],
            point = values[1],
            normal = values[2],
            distance = values[3],
        };
        return true;
    }
}

/// <summary>Writes to the Console of the editor, and to log.txt in a finished game.</summary>
public static class Debug
{
    public static void Log(object text, [CallerFilePath] string file = "", [CallerLineNumber] int line = 0) =>
        Write(0, text, file, line);

    public static void LogWarning(object text, [CallerFilePath] string file = "", [CallerLineNumber] int line = 0) =>
        Write(1, text, file, line);

    public static void LogError(object text, [CallerFilePath] string file = "", [CallerLineNumber] int line = 0) =>
        Write(2, text, file, line);

    private static void Write(int level, object text, string file, int line) =>
        Engine.Call(Function.Log, level, text?.ToString() ?? "null", file, line);
}

/// <summary>The Main Camera of the scene.</summary>
public static class Camera
{
    private static readonly NamedPart part = new("camera");

    public static Vector3 position { get => part.Get("position"); set => part.Set("position", value); }
    public static Vector3 rotation { get => part.Get("rotation"); set => part.Set("rotation", value); }
    public static Projection projection { get => part.GetChoice<Projection>("projection"); set => part.Set("projection", value.ToString()); }
    public static float size { get => part.Get("size"); set => part.Set("size", value); }
    public static float speed { get => part.Get("speed"); set => part.Set("speed", value); }
    public static float sensitivity { get => part.Get("sensitivity"); set => part.Set("sensitivity", value); }
    public static float fov { get => part.Get("fov"); set => part.Set("fov", value); }
    public static bool enabled { get => part.Get("enabled"); set => part.Set("enabled", value); }
    /// <summary>False when it has no place on the screen.</summary>
    public static bool shown { get => part.Get("shown"); set => part.Set("shown", value); }
    public static Vector2 areaPosition { get => part.Get("area_position"); set => part.Set("area_position", value); }
    public static Vector2 areaSize { get => part.Get("area_size"); set => part.Set("area_size", value); }
    public static Layout layout { get => part.GetChoice<Layout>("layout"); set => part.Set("layout", value.ToString()); }
    public static int order { get => part.Get("order"); set => part.Set("order", value); }
    /// <summary>One bit for each layer, such as <c>1 &lt;&lt; 3</c> for layer 3.</summary>
    public static int layers { get => part.Get("layers"); set => part.Set("layers", value); }
    public static bool showUi { get => part.Get("show_ui"); set => part.Set("show_ui", value); }
    public static float uiScale { get => part.Get("ui_scale"); set => part.Set("ui_scale", value); }

    public static Vector3 forward => part.Get("forward");
    public static Vector3 right => part.Get("right");
    public static Vector3 up => part.Get("up");
}

/// <summary>The light of the whole scene, like the sun.</summary>
public static class SceneLight
{
    private static readonly NamedPart part = new("light");

    public static Vector3 position { get => part.Get("position"); set => part.Set("position", value); }
    public static Vector3 rotation { get => part.Get("rotation"); set => part.Set("rotation", value); }
    public static Vector3 color { get => part.Get("color"); set => part.Set("color", value); }
    public static float intensity { get => part.Get("intensity"); set => part.Set("intensity", value); }
    public static float shadowStrength { get => part.Get("shadow_strength"); set => part.Set("shadow_strength", value); }
    public static bool enabled { get => part.Get("enabled"); set => part.Set("enabled", value); }
}

/// <summary>The light that is everywhere in the world, also in the shadows.</summary>
public static class GlobalLight
{
    private static readonly NamedPart part = new("global_light");

    public static Vector3 color { get => part.Get("color"); set => part.Set("color", value); }
    /// <summary>0 is none.</summary>
    public static float intensity { get => part.Get("intensity"); set => part.Set("intensity", value); }
}

/// <summary>The effects of the picture.</summary>
public static class Effects
{
    private static readonly NamedPart part = new("effects");

    public static float exposure { get => part.Get("exposure"); set => part.Set("exposure", value); }
    public static float glow { get => part.Get("glow"); set => part.Set("glow", value); }
    public static float glowThreshold { get => part.Get("glow_threshold"); set => part.Set("glow_threshold", value); }
    public static bool softHighlights { get => part.Get("soft_highlights"); set => part.Set("soft_highlights", value); }
}

/// <summary>The settings of the player. A finished game remembers them.</summary>
public static class Graphics
{
    private static readonly NamedPart part = new("graphics");

    public static Quality quality { get => part.GetChoice<Quality>("quality"); set => part.Set("quality", value.ToString()); }
    public static int antiAliasing { get => part.Get("anti_aliasing"); set => part.Set("anti_aliasing", value); }
    public static int textureSharpness { get => part.Get("texture_sharpness"); set => part.Set("texture_sharpness", value); }
    public static int shadows { get => part.Get("shadows"); set => part.Set("shadows", value); }
    public static int fpsLimit { get => part.Get("fps_limit"); set => part.Set("fps_limit", value); }
    public static float shadowDistance { get => part.Get("shadow_distance"); set => part.Set("shadow_distance", value); }
    public static float renderScale { get => part.Get("render_scale"); set => part.Set("render_scale", value); }
    public static bool hdr { get => part.Get("hdr"); set => part.Set("hdr", value); }
    /// <summary>The game uses it from its next start on.</summary>
    public static GraphicsCard card { get => part.GetChoice<GraphicsCard>("card"); set => part.Set("card", value.ToString()); }
    public static bool vsync { get => part.Get("vsync"); set => part.Set("vsync", value); }
}
