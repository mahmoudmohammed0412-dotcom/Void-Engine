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

/// <summary>
/// The names of an Xbox gamepad. On a PlayStation gamepad A is the cross, B the circle,
/// X the square and Y the triangle.
/// </summary>
public enum GamepadButton
{
    A, B, X, Y, LeftBumper, RightBumper, Back, Start, Guide, LeftStick, RightStick,
    DpadUp, DpadRight, DpadDown, DpadLeft,
}

/// <summary>Up to four gamepads. The first player is 1.</summary>
public static class Gamepad
{
    private static readonly NamedPart part = new("gamepad");

    private static Value Ask(string what, int player, string button = "") =>
        Engine.Call(Function.Gamepad, what, player, button);

    /// <summary>How many are connected.</summary>
    public static int count => (int)(float)Ask("count", 1);
    /// <summary>How far a stick must move until it counts, from 0 to 0.9.</summary>
    public static float deadZone { get => part.Get("dead_zone"); set => part.Set("dead_zone", value); }

    public static bool IsConnected(int player = 1) => Ask("is_connected", player);
    public static string Name(int player = 1) => Ask("name", player);

    /// <summary>True as long as the button is down.</summary>
    public static bool IsButtonDown(GamepadButton button, int player = 1) =>
        Ask("is_button_down", player, button.ToString());
    /// <summary>True only in the frame when the button goes down.</summary>
    public static bool IsButtonPressed(GamepadButton button, int player = 1) =>
        Ask("is_button_pressed", player, button.ToString());
    /// <summary>True only in the frame when the button goes up.</summary>
    public static bool IsButtonReleased(GamepadButton button, int player = 1) =>
        Ask("is_button_released", player, button.ToString());

    /// <summary>x is 1 at the right and y is 1 at the top.</summary>
    public static Vector2 LeftStick(int player = 1) => Ask("left_stick", player);
    public static Vector2 RightStick(int player = 1) => Ask("right_stick", player);
    /// <summary>From 0 to 1.</summary>
    public static float LeftTrigger(int player = 1) => Ask("left_trigger", player);
    public static float RightTrigger(int player = 1) => Ask("right_trigger", player);

    /// <summary>
    /// Shakes the gamepad for some seconds. strong is the slow, heavy motor and weak the fast,
    /// light one, from 0 to 1. A new one replaces the last one.
    /// </summary>
    public static void Vibrate(float strong, float weak, float seconds, int player = 1) =>
        Engine.Call(Function.Vibrate, player, strong, weak, seconds);
    public static void StopVibration(int player = 1) => Vibrate(0, 0, 0, player);
    public static bool CanVibrate(int player = 1) => Ask("can_vibrate", player);
    /// <summary>How strong every vibration is, from 0 to 1, for the options of a game.</summary>
    public static float vibration { get => part.Get("vibration"); set => part.Set("vibration", value); }
}

/// <summary>What happened in the network, see Network.Receive.</summary>
public struct NetworkEvent
{
    /// <summary>"joined", "left", "message", or "closed" when the connection to the host ended.</summary>
    public string kind;
    /// <summary>Who joined, left or sent the message.</summary>
    public int player;
    /// <summary>The message, or why the connection ended.</summary>
    public string text;
}

/// <summary>
/// Connects games on several computers. One player hosts and has the number 1, and the others join.
/// It stays connected when another scene opens.
/// </summary>
public static class Network
{
    /// <summary>"off", "joining", "hosting" or "joined".</summary>
    public static string state => Engine.Call(Function.Network, "state");
    public static bool isHost => state == "hosting";
    /// <summary>The number of this player: 1 for the host, 0 without a connection.</summary>
    public static int id => Engine.Call(Function.Network, "id");
    /// <summary>The numbers of all players, also of this one.</summary>
    public static int[] players => System.Array.ConvertAll(Words("players"), int.Parse);
    /// <summary>The addresses of this computer that others can join.</summary>
    public static string[] addresses => Words("addresses");

    private static string[] Words(string what) =>
        ((string)Engine.Call(Function.Network, what)).Split(' ', System.StringSplitOptions.RemoveEmptyEntries);

    /// <summary>Opens a game for others. Throws an EngineException when another program uses the port.</summary>
    public static void Host(int port, int mostPlayers = 8) => Engine.Call(Function.Network, "host", mostPlayers, port);
    /// <summary>Starts to connect. Then the state is "joined", or there is a "closed" event.</summary>
    public static void Join(string address, int port) => Engine.Call(Function.Network, "join", address, port);
    /// <summary>Leaves the game. The host ends it for everybody.</summary>
    public static void Stop() => Engine.Call(Function.Network, "stop");

    /// <summary>Always arrives, and in the right order. Without a player it is for all the others.</summary>
    public static void Send(string text, int player = 0) => Engine.Call(Function.Network, "send", text, player);
    /// <summary>Faster, but some get lost. For what comes again soon, such as the place of a player.</summary>
    public static void SendFast(string text, int player = 0) => Engine.Call(Function.Network, "send_fast", text, player);

    /// <summary>The next thing that happened. Call it until it returns false.</summary>
    public static bool Receive(out NetworkEvent found)
    {
        Value[] values = Engine.CallMany(Function.Network, "receive");
        found = default;
        if (values[0].isNone)
            return false;
        found = new NetworkEvent { kind = values[0], player = values[1], text = values[2] };
        return true;
    }
}

/// <summary>Sounds that belong to no object. For the others there is AudioSource.</summary>
public static class Audio
{
    private static readonly NamedPart part = new("audio");

    /// <summary>Of everything, from 0 to 1.</summary>
    public static float volume { get => part.Get("volume"); set => part.Set("volume", value); }

    /// <summary>Plays a file once, such as "Sounds/jump.wav".</summary>
    public static void Play(string sound, float volume = 1, float pitch = 1) =>
        Engine.Call(Function.PlaySound, sound, volume, pitch);

    /// <summary>From a place in the scene. It is silent after 50 units.</summary>
    public static void PlayAt(string sound, Vector3 place, float volume = 1, float pitch = 1) =>
        Engine.Call(Function.PlaySound, sound, volume, pitch, place);
}

public static class Time
{
    /// <summary>The time since the last frame, in seconds.</summary>
    public static float deltaTime => Engine.Call(Function.DeltaTime);
    /// <summary>The time since the program started, in seconds.</summary>
    public static float time => Engine.Call(Function.TotalTime);
    /// <summary>Like deltaTime, but it also goes on in a pause.</summary>
    public static float unscaledDeltaTime => Engine.Call(Function.RealDeltaTime);
    /// <summary>How fast the game runs: 0 is a pause, 0.5 is slow motion.</summary>
    public static float timeScale { get => Engine.Call(Function.TimeScale); set => Engine.Call(Function.SetTimeScale, value); }
}

public enum Shape { Cube, Sphere, Capsule, Plane }

public static class Scene
{
    /// <summary>The object with this name, or null.</summary>
    public static EngineObject Find(string name) => Engine.Call(Function.Find, name);

    /// <summary>A new empty object.</summary>
    public static EngineObject Create(string name) => Engine.Call(Function.Create, name, default(Value));

    /// <summary>A copy of a prefab, such as "Enemy" for Prefabs/Enemy.prefab.</summary>
    public static EngineObject Spawn(string prefab) => Engine.Call(Function.Spawn, prefab, default(Value));
    public static EngineObject Spawn(string prefab, Vector3 position) => Engine.Call(Function.Spawn, prefab, position);

    /// <summary>A new object that you can see, with a Collider.</summary>
    public static EngineObject Create(string name, Shape shape) =>
        Engine.Call(Function.Create, name, shape.ToString());

    public static EngineObject[] objects => Engine.CallObjects(Function.Objects);

    /// <summary>
    /// The button that Enter and A of a gamepad click. Set it to start a menu at a button.
    /// It is null while the player uses the mouse.
    /// </summary>
    public static EngineObject selectedButton
    {
        get => Engine.Call(Function.SelectedButton);
        set => Engine.Call(Function.SelectButton, value);
    }

    /// <summary>Opens another scene after this frame, such as "menu".</summary>
    public static void Load(string name) => Engine.Call(Function.LoadScene, name);

    /// <summary>Closes the game. In the editor it is the same as Stop.</summary>
    public static void Quit() => Engine.Call(Function.Quit);

    public static void SetBackground(Vector3 color) => Engine.Call(Function.SetBackground, color);
    public static void SetSky() => Engine.Call(Function.SetBackground, "Sky");

    /// <summary>
    /// Shows another sky: a folder of the assets with six pictures, such as "Skies/Night/", or one
    /// picture, such as "Skies/Sunset.jpg". "" is the first one.
    /// </summary>
    public static void SetSky(string picture) => Engine.Call(Function.SetSky, picture);

    /// <summary>The name from SetSky or the World settings. "" is the first sky.</summary>
    public static string sky => Engine.Call(Function.Sky);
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
    /// <summary>Nothing closer is drawn.</summary>
    public static float near { get => part.Get("near"); set => part.Set("near", value); }
    /// <summary>Nothing farther away is drawn.</summary>
    public static float far { get => part.Get("far"); set => part.Set("far", value); }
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
    /// <summary>1 changes nothing.</summary>
    public static float contrast { get => part.Get("contrast"); set => part.Set("contrast", value); }
    /// <summary>1 changes nothing, 0 is gray.</summary>
    public static float saturation { get => part.Get("saturation"); set => part.Set("saturation", value); }
    /// <summary>All colors are multiplied by it.</summary>
    public static Vector3 tint { get => part.Get("tint"); set => part.Set("tint", value); }
    /// <summary>Darker corners. 0 is none.</summary>
    public static float vignette { get => part.Get("vignette"); set => part.Set("vignette", value); }
    /// <summary>Rays of light around the sun. 0 is none.</summary>
    public static float sunShafts { get => part.Get("sun_shafts"); set => part.Set("sun_shafts", value); }
    /// <summary>Spots of light in the lens of the camera. 0 is none.</summary>
    public static float lensFlare { get => part.Get("lens_flare"); set => part.Set("lens_flare", value); }
    /// <summary>Blurs the edges of the picture away from its middle, for speed. 0 is none.</summary>
    public static float speedBlur { get => part.Get("speed_blur"); set => part.Set("speed_blur", value); }
    /// <summary>Colored edges at the sides of the picture. 0 is none.</summary>
    public static float fringe { get => part.Get("fringe"); set => part.Set("fringe", value); }
    /// <summary>The noise of film. 0 is none.</summary>
    public static float grain { get => part.Get("grain"); set => part.Set("grain", value); }
    /// <summary>Darker corners and places under things. 0 is none, 1 is natural.</summary>
    public static float ambientOcclusion { get => part.Get("ambient_occlusion"); set => part.Set("ambient_occlusion", value); }
    /// <summary>How far away a thing can be to make a place darker.</summary>
    public static float ambientOcclusionRadius { get => part.Get("ambient_occlusion_radius"); set => part.Set("ambient_occlusion_radius", value); }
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
    public static bool ambientOcclusion { get => part.Get("ambient_occlusion"); set => part.Set("ambient_occlusion", value); }
    public static bool hdr { get => part.Get("hdr"); set => part.Set("hdr", value); }
    /// <summary>The game uses it from its next start on.</summary>
    public static GraphicsCard card { get => part.GetChoice<GraphicsCard>("card"); set => part.Set("card", value.ToString()); }
    public static bool vsync { get => part.Get("vsync"); set => part.Set("vsync", value); }
}
