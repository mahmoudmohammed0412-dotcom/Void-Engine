<p align="center">
  <img src="docs/images/logo.png" width="180" alt="The logo of Void Engine: a black V with glowing edges in front of a bright star">
</p>

<h1 align="center">Void Engine</h1>

<p align="center">
  A 3D and 2D game engine in Rust, with an editor in the style of Unity.<br>
  Write your game in <b>Rust</b>, <b>C#</b> or <b>Lua</b>, and mix them in one project.
</p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="docs/getting-started.md">Getting started</a> ·
  <a href="docs/editor.md">The editor</a> ·
  <a href="#scripts">Scripts</a> ·
  <a href="docs/building.md">Building games</a> ·
  <a href="docs/architecture.md">How it works</a>
</p>

![The title of Void Engine from its loading screen](docs/images/title.jpg)

![Stormwing, a jet game made with Void Engine: an F-15 flies over the sea at sunset](docs/images/jet-flight.jpg)
*Stormwing, a jet game made with Void Engine*

![The editor: Inspector, Scene, Game, Hierarchy and Project panels](docs/images/editor.png)

## What it can do

**Editor**
- Hierarchy, Inspector, Scene, Game, Project, Console and Profiler panels that you can move
- Handles to move, turn and scale objects, undo and redo, play and stop
- Prefabs: use an object many times, and change all copies at once
- Every project has its own folder with its assets, scripts and finished games
- Scripts and shaders open in the [Zed](https://zed.dev) code editor

**Scripts**
- Rust, C# and Lua. Save a file, and the open editor loads the new code without a restart
- Fields of a script show in the Inspector. Drag objects and other scripts onto them

**Graphics** (OpenGL)
- Materials, your own shader files, 3D models from `.fbx` and `.obj`
- Realistic materials (PBR), reflection probes, soft shadows in corners (SSAO)
- Shadows, point lamps and spotlights, HDR, glow, smooth edges
- Film look: contrast, tint, vignette, sun shafts, lens flare, speed blur, grain
- Screen effects: your own shader over the whole picture, for volumetric clouds and haze
- Particles: fire, smoke, sparks, explosions, rain and your own, with a live preview
- Effects with parts: lights, particles, meshes and sprites on one timeline
- Several cameras: split screen, a small map, portals and screens in the world
- Directional light and a global light for the whole scene
- 2D: sprites with layers, a flat camera and a 2D view in the editor
- Skips what the camera can't see, and draws equal objects together

**Games**
- Playing with others: one player hosts and up to 8 can join, from Rust, Lua and C#
- Sound: music and effects from `.wav`, `.mp3`, `.ogg` and `.flac`, also from a place in the world
- Keyboard, mouse, and gamepads for up to four players, with vibration and menus
- Physics with [Rapier](https://rapier.rs): bodies, colliders, touching, raycasts.
  2D and 3D have a world of their own, and one scene can use both
- UI for your game: texts, images, buttons and more, arranged in rows, columns and grids. Arabic text
  works too
- **Build Game** makes a folder you can send to others, with only the files the game needs

## Download

Get the newest version from [Releases](https://github.com/mahmoudmohammed0412-dotcom/Void-Engine/releases), for Windows 10 or 11 (64 bit). Unpack the
zip and open `Void Engine.exe`. Rust, .NET and the compilers for your scripts are inside, so you don't
need to install them. The [Zed](https://zed.dev) editor is recommended for writing scripts.

Windows may warn before the first start, because the program is not signed.

### New in v0.0.4

- **Prefabs:** make one from any object, use it in every scene, and change all copies at once. Scripts can
  make copies while the game runs
- **Playing with others:** one player hosts and up to 8 can join, from Rust, C# and Lua
- **Better realistic materials** (PBR), with pictures for dark gaps and repeated textures
- **Reflection probes:** shiny things reflect the room around them
- **Soft shadows in corners** (SSAO)
- **Choose the sky** of each scene: six pictures, a panorama or a cross, also from scripts
- **Speed of time:** scripts can slow the game down or stop it, for a pause menu
- The folder of a project is now called `Assets`. Projects of older versions are changed when you open
  them, and then older versions can't open them

## Screenshots

| | |
|---|---|
| ![](docs/images/lamps.png)<br>Lamps and spotlights with shadows | ![](docs/images/glow.png)<br>HDR and glow |
| ![](docs/images/water.png)<br>Water, toon and lightning shaders | ![](docs/images/portals.png)<br>Portals and a screen with its own camera |
| ![](docs/images/split-screen.png)<br>Split screen for two players, with a map | ![](docs/images/platformer.png)<br>A 2D game |
| ![](docs/images/particles.png)<br>Particles | ![](docs/images/effect.png)<br>An effect with its timeline |
| ![](docs/images/ui-layout.png)<br>UI that arranges itself | ![](docs/images/jet-cockpit.jpg)<br>The cockpit in Stormwing |

## Build it yourself

You need Windows 10 or 11 (64 bit), [Rust](https://rustup.rs) and the C++ build tools of
[Visual Studio](https://visualstudio.microsoft.com/visual-cpp-build-tools/). For scripts in C# you
also need the [.NET SDK](https://dotnet.microsoft.com/download), version 9 or newer.

```powershell
git clone https://github.com/mahmoudmohammed0412-dotcom/Void-Engine.git
cd Void-Engine
cargo run
```

All libraries are in `thirdparty`, so cargo downloads nothing. The first build takes several minutes.
Then the start window opens: choose **New Project**, and
**With the samples** to try the scenes from the pictures above. [Getting started](docs/getting-started.md) shows
the way to a first game.

## Scripts

This turns an object. It is the same script in the three languages:

**C#**
```csharp
using VOID;

public class Turner : Behaviour
{
    public float speed = 90;

    void Update()
    {
        transform.rotation += Vector3.up * speed * Time.deltaTime;
    }
}
```

**Lua**
```lua
speed = 90

function update(dt)
    transform.rotation.y = transform.rotation.y + speed * dt
end
```

**Rust**
```rust
use VOID::component::{Behaviour, ScriptContext};

#[derive(Behaviour)]
pub struct Turner {
    pub speed: f32,
}

impl Default for Turner {
    fn default() -> Self {
        Self { speed: 90.0 }
    }
}

impl Behaviour for Turner {
    fn update(&mut self, ctx: &mut ScriptContext) {
        let delta = ctx.engine.time.delta();
        ctx.transform().rotation.y += self.speed * delta;
    }
}
```

| Language | Good for | Guide |
|---|---|---|
| Lua | The easiest start | [Lua guide](docs/scripting-lua.md) |
| C# | People who know Unity | [C# guide](docs/scripting-csharp.md) |
| Rust | The most speed, and the whole engine | [Rust guide](docs/scripting.md) |

## Guides

- [Getting started](docs/getting-started.md): from the download to a cube that falls
- [The editor](docs/editor.md): panels, mouse and keys
- [Building](docs/building.md): send a game, or the engine itself, to others
- [How it works](docs/architecture.md): the parts of the code, for people who want to change it

## State

Void Engine is a personal project and still changes. It only runs on Windows for now. It started as an
engine in Java and was written again in Rust.

## Made with

[Rapier](https://rapier.rs) (physics), [Dear ImGui](https://github.com/ocornut/imgui) (editor),
[GLFW](https://www.glfw.org) (windows), [ufbx](https://github.com/ufbx/ufbx) (models),
[mlua](https://github.com/mlua-rs/mlua) and [Lua](https://www.lua.org), [FreeType](https://freetype.org),
[miniaudio](https://miniaud.io) (sound),
[glam](https://github.com/bitshifter/glam-rs), [Taffy](https://github.com/DioxusLabs/taffy) (UI layout) and more. They are in `thirdparty`, each with its own
license.

The engine itself has no license yet: you can read the code here, but please ask before you use it in
your own project. The sky and the metal picture in `Assets` are samples from others.

The jet in the pictures of Stormwing is based on
["McDonnell Douglas F-15 Eagle Fighter Jet"](https://sketchfab.com/3d-models/mcdonnell-douglas-f-15-eagle-fighter-jet-703a300c4e0546429a9f9038b3344a5d)
by [Muhamad Mirza Arrafi](https://sketchfab.com/MirzaArrafiERV_45),
[CC BY 4.0](http://creativecommons.org/licenses/by/4.0/), with changes.
