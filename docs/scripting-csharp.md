# Scripts in C#

C# scripts look almost like the ones in Unity. They are files in `Assets/Scripts`, and the editor
compiles them when you save. You need the [.NET SDK](https://dotnet.microsoft.com/download),
version 9 or newer. The players of a finished game need nothing.

- [Your first script](#your-first-script)
- [What the engine calls](#what-the-engine-calls)
- [Fields in the Inspector](#fields-in-the-inspector)
- [Objects](#objects)
- [Components](#components)
- [Other scripts](#other-scripts)
- [Keys, mouse and time](#keys-mouse-and-time)
- [Vectors](#vectors)
- [Physics](#physics)
- [The scene, the camera and the light](#the-scene-the-camera-and-the-light)
- [Graphics settings](#graphics-settings)
- [The Console and errors](#the-console-and-errors)
- [Good to know](#good-to-know)
- [Differences from Unity](#differences-from-unity)

## Your first script

1. Right click in the **Project** panel, choose **Create > C# Script** and write a name, such as `Player`.
   Zed opens the new file.
2. Drag the file on an object, or use **Add Component > Scripts**.
3. Press **Play**.

```csharp
using VOID;

public class Player : Behaviour
{
    public float speed = 5;

    void Update()
    {
        if (Input.IsKeyDown(KeyCode.D))
            transform.position += Vector3.right * speed * Time.deltaTime;
        if (Input.IsKeyDown(KeyCode.A))
            transform.position += Vector3.left * speed * Time.deltaTime;
    }
}
```

The class must have the name of its file: `Player.cs` has `class Player`. A file can have more
classes, and files without a script are fine too.

When you save while the game plays, it goes on with the new code. The scripts keep the values that
changed since Play.

## What the engine calls

Write only the ones you need. They can be private, as here.

| Method | When |
|---|---|
| `void Start()` | Once, before the first `Update` |
| `void Update()` | In every frame |
| `void OnCollisionEnter(EngineObject other)` | The object starts to touch another one |
| `void OnCollisionExit(EngineObject other)` | It does not touch it any more |
| `void OnTriggerEnter(EngineObject other)` | Something comes into a trigger |
| `void OnTriggerExit(EngineObject other)` | It leaves the trigger |
| `void OnClick()` | The `UiButton` of the object was clicked |

`other` is optional.

## Fields in the Inspector

```csharp
using VOID;

public class Enemy : Behaviour
{
    public int lives = 3;
    public string title = "Bat";
    public Vector3 home = new Vector3(0, 1, 0);

    // drag an object from the Hierarchy on these
    public EngineObject target;
    public Rigidbody body;
    public Player player;

    [SerializeField] bool angry;
    [HideInInspector] public int score;

    void Update()
    {
        if (target && angry)
            transform.LookAt(target.transform.position);
    }
}
```

The Inspector shows public fields of the types `int`, `float`, `bool`, `string`, `Vector3`,
`EngineObject`, a component and another C# script. `[SerializeField]` also shows a private one, and
`[HideInInspector]` hides a public one.

## Objects

`engineObject` is the object of the script, like `gameObject` in Unity.

```csharp
EngineObject door = Scene.Find("Door");        // null when there is none
if (door)
{
    door.name = "Open Door";
    door.active = false;                       // switches it off
    door.parent = engineObject;                // null for no parent
}

EngineObject ball = Scene.Create("Ball", Shape.Sphere);
ball.transform.position = transform.position + Vector3.up * 2;

EngineObject copy = Instantiate(ball, new Vector3(0, 5, 0));
Destroy(copy);                                 // now `copy == null` is true

foreach (EngineObject child in engineObject.children)
    child.active = true;
```

The shapes are `Cube`, `Sphere`, `Capsule` and `Plane`. Two objects can not have the same name, so
a second `Ball` is `Ball (1)`.

### Prefabs

A prefab is an object that is saved in a file, with its children, components and scripts. Make one in the
editor, see [Prefabs](editor.md#prefabs), and a script can make copies of it:

```csharp
EngineObject enemy = Instantiate("Enemy", new Vector3(0, 1, 5));   // Assets/Prefabs/Enemy.prefab
EngineObject other = Scene.Spawn("Prefabs/Enemy.prefab");          // the same, at 0, 0, 0
enemy.name = "Boss";
```

A prefab in another folder needs its whole name, such as `"Enemies/Bat.prefab"`. A missing file stops the
script with an error in the Console.

## Components

```csharp
Rigidbody body = engineObject.AddComponent<Rigidbody>();
body.mass = 2;
Material material = GetComponent<Material>();  // null when there is none
if (material)
    material.color = new Vector3(1, 0, 0);
if (body.enabled)
    engineObject.RemoveComponent<Rigidbody>();
```

| Component | Values |
|---|---|
| `Transform` | `position`, `rotation` in degrees, `scale`, `LookAt(place)`, and to read: `worldPosition`, `forward`, `right`, `up` |
| `Material` | `color`, and all values of the shader with `Get("name")` and `Set("name", value)` |
| `MeshRender` | `castShadows` |
| `SpriteRender` | `texture`, `color`, `size`, `layer`, `flipX`, `flipY`, `pixelArt`, `columns`, `rows`, `frame` |
| `ViewCamera` | `projection`, `fov`, `size`, `near`, `far`, `target`, `texture`, `textureWidth`, `textureHeight`, `main`, `fly`, `speed`, `sensitivity`, and what is in **More cameras** |
| `ScreenEffect` | `scale`, `smoothing`, `order`. See the [Rust guide](scripting.md#effects-over-the-whole-picture) |
| `Portal` | `exit`, the name of the other object |
| `Lamp` | `kind`, `color`, `intensity`, `range`, `angle`, `softness`, `shadowStrength`, `fromPosition` |
| `ParticleSystem` | `Play()`, `Stop()`, `Clear()`, `Emit(20)`, `UsePreset(ParticlePreset.Fire)`, and what is in **Particles** |
| `AudioSource` | `Play()`, `Pause()`, `Stop()`, `sound`, `volume`, `pitch`, `looping`, `playOnStart`, `in3D`, `near`, `far`, and to read: `isPlaying`, `time` |
| `EffectPlayer` | `Play()`, `Stop()`, `playOnStart`, `looping`, `loopDelay`, `destroyOnEnd`, and to read: `isPlaying`, `time` |
| `EffectPart` | `start`, `length`, `fadeIn`, `fadeOut`, `startScale`, `endScale` |
| `Rigidbody` | `mass`, `drag`, `angularDrag`, `useGravity`, `isKinematic`, `continuous`, `flat`, `velocity`, `angularVelocity` |
| `Collider` | `shape`, `center`, `isTrigger`, `friction`, `bounciness`, and `size`, `radius` or `height` |
| `Rigidbody2D` | `mass`, `drag`, `angularDrag`, `gravityScale`, `isKinematic`, `continuous`, `freezeRotation`, `velocity`, `angularVelocity` |
| `Collider2D` | `shape`, `center`, `isTrigger`, `oneWay`, `friction`, `bounciness`, and `size`, `radius` or `height` |
| `RectTransform` | `anchor`, `position`, `size`, `grow`, `fit` |
| `UiText` | `text`, `size`, `color`, `align`, `shadow` |
| `UiImage` | `texture`, `color`, `fill`, `rounding` |
| `UiButton` | `navigation`. It calls `OnClick()` |
| `UiLayout` | `kind`, `columns`, `spacing`, `padding`, `align`, `crossAlign`, see **Automatic layout for the UI** |

The colors of `Material`, `Lamp` and the light are a `Vector3` with red, green and blue from 0 to 1.
The ones of `SpriteRender`, `UiText` and `UiImage` are a `Vector4`, its last number is 0 for
invisible. A color above 1 glows.

```csharp
GetComponent<Material>().Set("shininess", 0.8f);
float shininess = GetComponent<Material>().Get("shininess");
```

## Automatic layout for the UI

Add a **UiLayout** to an object, and it arranges the elements below it. They need no positions, and
when you add, hide or remove one, the others move by themselves.

| Field of `UiLayout` | What it does |
|---|---|
| `kind` | `UiLayoutKind.Row` next to each other, `Column` under each other, or `Grid` |
| `columns` | How many are in one row of a Grid |
| `spacing`, `padding` | The space between the elements, and between them and the sides |
| `align` | Along the layout: `LayoutAlign.Start`, `Center`, `End` or `SpaceBetween` |
| `crossAlign` | Across it: `LayoutAlign.Start`, `Center`, `End` or `CrossAlign.Stretch`, which makes them as big as the layout |

Two fields of `RectTransform` are for this:

- `grow`: the element takes the space that is left in a row or a column. With 2 it gets twice as much
  as one with 1. A health bar beside a name uses it.
- `fit`: a text is as big as its words, and a layout as big as what is in it.

An element with the anchor `Stretch` stays out of the layout and fills it, such as a background.

A menu with a button for each level:

```csharp
using VOID;

public class LevelMenu : Behaviour
{
    public int levels = 3;

    void Start()
    {
        UiLayout layout = engineObject.AddComponent<UiLayout>();
        layout.kind = UiLayoutKind.Column;
        layout.padding = 20;
        layout.crossAlign = CrossAlign.Stretch;
        for (int level = 1; level <= levels; level++)
        {
            EngineObject button = Scene.Create("Level " + level);
            button.parent = engineObject;
            button.AddComponent<RectTransform>().size = new Vector2(200, 50);
            button.AddComponent<UiImage>().color = new Vector4(0.2f, 0.5f, 0.9f, 1);
            button.AddComponent<UiText>().text = "Level " + level;
            button.AddComponent<UiButton>();
        }
    }
}
```

## Other scripts

```csharp
using VOID;

public class Health : Behaviour
{
    public int lives = 3;

    public void Hit(int damage)
    {
        lives -= damage;
        if (lives <= 0)
            Destroy(engineObject);
    }
}
```

```csharp
using VOID;

public class Bullet : Behaviour
{
    void OnCollisionEnter(EngineObject other)
    {
        Health health = other.GetComponent<Health>();
        if (health)
            health.Hit(1);
        Destroy(engineObject);
    }
}
```

`AddComponent<Bullet>()` puts a script on an object.

A script in Rust works by the name of its fields:

```csharp
RustScript shooter = engineObject.GetRustScript("BallShooter");   // null when there is none
if (shooter)
    shooter.Set("speed", 30f);
```

Scripts in C# and Lua can be on the same object, but they can not get each other.

## Keys, mouse and time

```csharp
if (Input.IsKeyDown(KeyCode.W)) { }              // as long as it is down
if (Input.IsKeyPressed(KeyCode.Space)) { }       // only when it goes down
if (Input.IsKeyReleased(KeyCode.LeftShift)) { }  // only when it goes up
if (Mouse.IsButtonPressed(MouseCode.Left))
    Debug.Log(Mouse.position);
transform.rotation += new Vector3(0, Mouse.delta.x, 0);
Mouse.isCursorVisible = false;
float seconds = Time.time;                       // since the program started
float frame = Time.deltaTime;                    // since the last frame
Time.timeScale = 0;                              // a pause. 0.5 is slow motion, 1 is normal
float real = Time.unscaledDeltaTime;             // also goes on in a pause
```

The number keys are `KeyCode.Zero` to `KeyCode.Nine`.

## Playing with others

One player hosts and is number 1. The others connect to the address of the host. Every script and every player has
its own copy of the game, so a game sends what the others must know: where its player is, and what it did.

| C# | What it does |
|---|---|
| `Network.Host(port, mostPlayers)` | Opens a game. Throws an `EngineException` when another program uses the port |
| `Network.Join(address, port)` | Starts to connect |
| `Network.Stop()` | Leaves. The host ends the game for everybody |
| `Network.state` | `"off"`, `"joining"`, `"hosting"` or `"joined"` |
| `Network.isHost`, `Network.id` | The number of this player, 0 without a connection |
| `Network.players`, `Network.addresses` | All players, and the addresses that others can join |
| `Network.Send(text, player)` | Always arrives, in the right order. Without a player it is for all the others |
| `Network.SendFast(text, player)` | Faster, but some get lost. For what comes again soon, such as a place |
| `Network.Receive(out var found)` | The next event. `false` when there is none |

An event has a `kind`, a `player` and a `text`. The kinds are `"joined"`, `"left"`, `"message"` and `"closed"`. The
text of `"closed"` is the reason.

```csharp
public class Chat : Behaviour
{
    void Update()
    {
        if (Input.IsKeyPressed(KeyCode.H))
            Network.Send("Hello!");

        while (Network.Receive(out var found))
        {
            if (found.kind == "message")
                Debug.Log($"Player {found.player}: {found.text}");
        }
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

## Gamepad

```csharp
public class PadPlayer : Behaviour
{
    public float speed = 5;

    void Update()
    {
        Vector2 stick = Gamepad.LeftStick();
        transform.position += new Vector3(stick.x, 0, -stick.y) * speed * Time.deltaTime;
        if (Gamepad.IsButtonPressed(GamepadButton.A))
            Audio.Play("Sounds/jump.wav");
    }
}
```

- `IsButtonDown`, `IsButtonPressed` and `IsButtonReleased` work as for the keys.
- `LeftStick()` and `RightStick()` are 1 at the right and at the top. `LeftTrigger()` and `RightTrigger()`
  go from 0 to 1.
- `Gamepad.IsConnected()`, `Gamepad.Name()`, `Gamepad.count` and `Gamepad.deadZone`.
- For more players, give the number at the end: `Gamepad.LeftStick(2)`. There can be four.
- On a PlayStation gamepad `A` is the cross, `B` the circle, `X` the square and `Y` the triangle.

`Gamepad.Vibrate(strong, weak, seconds)` shakes it. The strong motor is slow and heavy, for hits. The weak one is
fast and light. Both go from 0 to 1:

```csharp
public class Bump : Behaviour
{
    void OnCollisionEnter(EngineObject other)
    {
        Gamepad.Vibrate(1, 0.4f, 0.25f);
    }
}
```

- `Gamepad.StopVibration()` ends it before its time.
- `Gamepad.vibration` is how strong every vibration is, from 0 to 1, for the options of a game.
- Xbox gamepads and the ones that work like them can shake. A PlayStation gamepad only can when a program such as
  Steam shows it as an Xbox one. `Gamepad.CanVibrate()` tells it.

### Menus

The arrow keys, the D-pad and the left stick move between the buttons of the game UI, and Enter or `A` clicks the
selected one. It works without a script. Set `Scene.selectedButton` to select one, such as the first button when a
menu opens. It is `null` while the player uses the mouse.

For a button that shows while the player moves, switch off **Navigation** in the Inspector, or set
`GetComponent<UiButton>().navigation = false`.

## Sound

Put `.wav`, `.mp3`, `.ogg` or `.flac` files in your assets, for example in `Assets/Sounds`.
`Audio.Play("Sounds/jump.wav")` plays one once, `Audio.PlayAt("Sounds/boom.wav", transform.position)` plays
it from a place, and both can also have a volume and a pitch. `Audio.volume` is for everything.

For music, and for sounds that you want to stop or that move, add an `AudioSource`:

```csharp
public class Radio : Behaviour
{
    private AudioSource music;

    void Start()
    {
        music = engineObject.AddComponent<AudioSource>();
        music.sound = "Sounds/music.ogg";
        music.looping = true;
    }

    void Update()
    {
        if (!Input.IsKeyPressed(KeyCode.M)) return;
        if (music.isPlaying) music.Pause();
        else music.Play();
    }
}
```

It also has `Stop()`, `volume`, `pitch`, `playOnStart`, `in3D`, `near`, `far` and `time`. The
[Rust guide](scripting.md#sound) explains them.

## Vectors

`Vector2`, `Vector3` and `Vector4` can be added, subtracted and multiplied.

```csharp
Vector3 way = new Vector3(3, 0, 4) - Vector3.zero;
float length = way.magnitude;                    // 5
Vector3 direction = way.normalized;
Vector3 middle = Vector3.Lerp(Vector3.zero, way, 0.5f);
float distance = Vector3.Distance(transform.position, way);
Vector3 side = Vector3.Cross(Vector3.up, direction);
```

`Vector3.forward` is `(0, 0, -1)` in this engine. For numbers, use `MathF.Sin(x)` and
`Random.Shared.NextSingle()` with `using System;` at the top of the file.

## Physics

```csharp
Rigidbody body = GetComponent<Rigidbody>();
if (body && Input.IsKeyPressed(KeyCode.Space))
    body.AddImpulse(Vector3.up * 5);             // one push
if (body)
    body.AddForce(Vector3.right * 10);           // in every frame, like an engine

if (Physics.Raycast(transform.position, Vector3.down, out RaycastHit hit, 10, engineObject))
    Debug.Log($"{hit.engineObject.name} is {hit.distance} below");
Physics.gravity = new Vector3(0, -3, 0);
```

The last value of `Raycast` is an object that it ignores. `AddTorque` and `AddTorqueImpulse` turn
the object.

### 2D physics

`Rigidbody2D` and `Collider2D` have a faster world of their own, which only knows x and y. An object
has either these or the 3D ones, and the two kinds never touch each other. `OnCollisionEnter2D` and the
others with `2D` work as in Unity, and so do the names without it.

```csharp
Rigidbody2D body2D = GetComponent<Rigidbody2D>();
Vector2 place = new Vector2(transform.position.x, transform.position.y);
bool isOnGround = Physics2D.Raycast(place, new Vector2(0, -1), out RaycastHit2D ground, 0.6f, engineObject);
if (body2D && isOnGround && Input.IsKeyPressed(KeyCode.Space))
    body2D.AddImpulse(new Vector2(0, 6));
```

## The scene, the camera and the light

```csharp
Camera.position = new Vector3(0, 5, 10);
Camera.rotation = new Vector3(-20, 0, 0);
Camera.fov = 70;
Camera.projection = Projection.Perspective;
SceneLight.intensity = 0.5f;
SceneLight.color = new Vector3(1, 0.9f, 0.7f);
GlobalLight.intensity = 0.1f;                    // everywhere, also in the shadows
Effects.glow = 0.8f;
Scene.SetBackground(new Vector3(0.1f, 0.1f, 0.2f));
Scene.SetSky();
Scene.SetSky("Skies/Night/");                    // or one picture, "" is the first sky
if (Input.IsKeyPressed(KeyCode.Enter))
    Scene.Load("menu");                          // Assets/Scenes/menu.scene
if (Input.IsKeyPressed(KeyCode.Escape))
    Scene.Quit();
```

`Camera` is the main camera, a normal object with a `ViewCamera` whose `main` is on. `SceneLight` is the
sun, an object with a `Lamp` of the kind `Directional`. A change here also changes the object, and the
other way around. `Camera` also has `size`, `near`, `far`, `speed`, `sensitivity`, `enabled`, `forward`,
`right` and `up`. `Effects` has `exposure`, `glow`, `glowThreshold`,
`softHighlights`, `ambientOcclusion`, `ambientOcclusionRadius`, `contrast`, `saturation`, `tint`, `vignette`, `sunShafts`, `lensFlare`, `speedBlur`,
`fringe` and `grain`. The [Rust guide](scripting.md#effects) explains them.

A `ReflectionProbe` gives `Lit` materials near it a reflection of the room. It has `size`, `intensity`,
`blend`, `boxProjection`, `resolution` and `realtime`, see the
[Rust guide](scripting.md#reflection-probes).

### Particles

A `ParticleSystem` is an effect such as fire, smoke or rain. Add a ready one in the editor with
**GameObject > Effects**, or in a script:

```csharp
public class Bomb : Behaviour
{
    void OnCollisionEnter(EngineObject other)
    {
        EngineObject boom = Scene.Create("Boom");
        boom.transform.position = transform.position;
        ParticleSystem effect = boom.AddComponent<ParticleSystem>();
        effect.UsePreset(ParticlePreset.Explosion);
        effect.looping = false;
        effect.destroyOnEnd = true;
    }
}
```

`Emit(20)` makes 20 now, also when it is stopped. `isPlaying` and `count` can only be read.
`startColor`, `endColor`, `startSize` and `endSize` are the first and the last value in the life of a
particle, and the Inspector can have more between them. The others are the ones of the
[Rust guide](scripting.md#particles), written like `maxParticles`: `rate`, `burst`, `lifetime`, `speed`,
`size`, `gravity`, `shape`, `blend`, `texture`, `brightness` and so on.

### Effects with several parts

An `EffectPlayer` plays all objects below it that have an `EffectPart`, each at its own time, such as
a flash, fire and smoke. Make one in the editor with **GameObject > Effects > Big Explosion**, switch off
**Play On Start**, and play a copy of it:

```csharp
public class Rocket : Behaviour
{
    public EngineObject explosion;

    void OnCollisionEnter(EngineObject other)
    {
        if (explosion == null) return;
        EngineObject boom = Instantiate(explosion, transform.position);
        EffectPlayer effect = boom.GetComponent<EffectPlayer>();
        effect.destroyOnEnd = true;
        effect.Play();
    }
}
```

The [Rust guide](scripting.md#effects-with-several-parts) explains the values.

### More cameras

A `ViewCamera` is a camera. It looks where its object looks. The names here also work for
`Camera`, the main one, and `Camera.shown = false` takes that one off the screen.

| Name | What it is |
|---|---|
| `areaPosition`, `areaSize` | The lower left corner and the size of its area. The whole screen goes from 0 to 1 |
| `layout` | Sets both: `Layout.FullScreen`, `LeftHalf`, `RightHalf`, `TopHalf`, `BottomHalf`, `TopLeft`, `TopRight`, `BottomLeft`, `BottomRight` or `Corner` |
| `order` | A camera with a higher order is on top |
| `layers` | One bit for each layer that it sees |
| `showUi`, `uiScale` | If its area has the game UI, and how big it is. The UI already fits the area |

`engineObject.layer` is a number from 0 to 15, and `layers` works like `cullingMask` in Unity:

```csharp
using VOID;

public class SplitScreen : Behaviour
{
    void Start()
    {
        var second = engineObject.AddComponent<ViewCamera>();
        second.layout = Layout.RightHalf;
        second.showUi = true;
        second.layers = ~(1 << 1);
        Camera.layout = Layout.LeftHalf;
    }
}
```

With `target = ViewTarget.Texture` it draws into the texture `camera:` and its name. Materials, sprites
and UI images can show it. Choose it in the Inspector, or write it:

```csharp
var eye = Scene.Create("Mirror Eye").AddComponent<ViewCamera>();
eye.target = ViewTarget.Texture;
eye.texture = "Mirror";
Scene.Create("Mirror").AddComponent<SpriteRender>().texture = "camera:Mirror";
```

A `Portal` turns the mesh of its object into a window to the object with the name in `exit`. You look out
of its +Z side. It only shows the other side. To send the player through, your script changes the position.

## Graphics settings

```csharp
using VOID;

public class QualityButton : Behaviour
{
    void OnClick()
    {
        Graphics.quality = Graphics.shadows > 0 ? Quality.Low : Quality.High;
        GetComponent<UiText>().text = Graphics.shadows > 0 ? "High" : "Low";
    }
}
```

`Graphics` also has `antiAliasing`, `textureSharpness`, `shadows`, `shadowDistance`, `hdr`, `ambientOcclusion`,
`renderScale`, `vsync` and `fpsLimit`. A finished game remembers them. On a computer with two graphics
cards, `Graphics.card = GraphicsCard.Fast` works from the next start of the game on.

## The Console and errors

```csharp
Debug.Log("speed is " + 5);
Debug.LogWarning("this is yellow");
Debug.LogError("this is red, and the script goes on");
```

A finished game writes the same to `log.txt`.

- **The code does not compile:** the Console shows the file and the line, and the last version that
  worked stays. Click the error to open it in Zed.
- **An error while the game plays:** only this script stops, the others go on. It gets another
  chance as soon as you save new code.

## Good to know

- **Do not write an endless loop.** The engine waits for the end of each method, so
  `while (true)` freezes the editor. Save your scene before you try something risky.
- **Use the engine only in methods that it calls,** not in the value of a field, in a constructor or
  in another thread. `public float start = Time.time;` does not work, write it in `Start()`.
- **`transform.position.x = 1` does not compile,** as in Unity. Write
  `transform.position += Vector3.right`, or change a copy and put it back.
- **Packages from NuGet** do not work. Everything of .NET itself does.
- **The engine app** (File > Build Engine App) has its own .NET, so its users install nothing.
- **Build Game** adds the parts of .NET that your scripts use, and compiles the scripts.
  Your `.cs` files are not in the game.
- `Scripts.csproj` next to `Cargo.toml` is only for the help in Zed, which needs its C# extension.

## Differences from Unity

| Unity | Here |
|---|---|
| `MonoBehaviour` | `Behaviour` |
| `gameObject`, `GameObject` | `engineObject`, `EngineObject` |
| `GameObject.Find("a")` | `Scene.Find("a")` |
| `Input.GetKey(KeyCode.W)` | `Input.IsKeyDown(KeyCode.W)` |
| `Input.GetKeyDown(KeyCode.W)` | `Input.IsKeyPressed(KeyCode.W)` |
| `transform.eulerAngles` | `transform.rotation`, always in degrees |
| `SceneManager.LoadScene("a")` | `Scene.Load("a")` |
| `Camera.main` | `Camera` |
| `Instantiate(prefab, place, rotation)` | `Instantiate("Enemy", place)` |
| `source.PlayOneShot(clip)` | `Audio.Play("Sounds/a.wav")` |
| `source.spatialBlend = 1` | `source.in3D = true` |
| `Input.GetAxis("Horizontal")` | `Gamepad.LeftStick().x` |
| `Color` | `Vector3` or `Vector4` |
| `OnCollisionEnter(Collision c)` | `OnCollisionEnter(EngineObject other)` |

`Awake`, `FixedUpdate`, `LateUpdate`, coroutines and `Destroy(target, seconds)` do not
exist yet.
