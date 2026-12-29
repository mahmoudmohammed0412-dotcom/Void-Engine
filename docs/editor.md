# The editor

![The editor with a scene](images/editor.png)

| Panel | What it does |
|---|---|
| **Inspector** | The components of the selected object, with all their values |
| **Scene** | Your world, with its own camera. Click objects to select them |
| **Game** | What the player sees |
| **Hierarchy** | All objects, also the cameras and lights. Drag one on another to make it a child. The globe button shows the **World** |
| **Project** | The files in `Assets`. Right click to create, rename and delete |
| **Console** | Messages of scripts and errors. A click opens the line |
| **Profiler** | Where the time of a frame goes |

Drag the tab of a panel to move it. The editor remembers the places.

## Keys

| Key | What it does |
|---|---|
| Ctrl+P | Play and stop |
| Esc | Frees the mouse during Play |
| Ctrl+S, Ctrl+Shift+S | Save the scene, save it with another name |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| Ctrl+B | Build Game |
| W, E, R | Move, turn, scale |
| 2 | 2D view in the Scene |
| F | Look at the selected object |
| Ctrl+D, F2, Del | Duplicate, rename, delete |
| Ctrl+Shift+F | Put the selected camera, or the main one, where you look from |

## Moving in the Scene

| Mouse | What it does |
|---|---|
| Hold the right button | Look around. W A S D fly, Q and E go down and up, Shift is faster |
| The wheel while the right button is down | The speed of the camera |
| Hold the middle button | Slide |
| The wheel | Closer and farther |
| Alt + left button | Turn around a point |
| Alt + right button | Closer and farther |

In the 2D view the right button slides too.

## The Inspector

- The switch in the header of a component turns it off and on.
- The **⋮** menu has Reset, Copy, Paste, Move and Remove. You can also drag a header to change the order.
- **Add Component** has a search box, and lists your scripts too.
- Fields of scripts that point to an object, a script or a component: drag an object from the Hierarchy
  on them.

![Lamps with their range in the Scene](images/lamps.png)

## Cameras, lights and the world

- **GameObject > Camera** adds a camera. The first one is the main camera and fills the screen. A scene
  can have many, or none.
- **GameObject > Light > Directional Light** is the sun. It shines where it looks. Only one works at a
  time.
- The globe button in the Hierarchy shows the **World**: the background with the **Sky** (see
  [Rust guide](scripting.md#the-sky)), the **Global Light** that is
  everywhere, and the effects.
- Scenes of older versions open with their camera and light as objects, and look the same.
- **GameObject > Light > Reflection Probe** makes shiny things reflect the room around them, not only the
  sky. Make its box as big as the room.
- **Dark Corners** in the effects of the World are soft shadows where things touch.

## Prefabs

A prefab is an object that you use many times: an enemy, a tree, a lamp. Change the prefab, and every copy
in every scene changes too.

- **Make one:** drag an object from the Hierarchy into the Project panel. Or right click there and choose
  **Create > Prefab of ...**, or **Empty Prefab** for a new one. Right click on an object has **Create
  Prefab** too.
- **Use it:** drag it into the Scene or the Hierarchy. Copies are green with a blue name.
- **Change it:** double click the prefab. It opens alone, and **Save** (Ctrl+S) changes all copies. **Back to
  the scene** brings you back.
- **Or change a copy** and click **Apply** in the Inspector to give the changes to all others. **Revert** makes
  the copy the same as the prefab again, and **Unpack** makes it a normal object.

What you changed in one copy stays, such as its color, when the prefab changes something else. The place,
the turn and the name always belong to the copy. A prefab can have other prefabs inside.

Scripts make copies while the game runs, see the guides for [Rust](scripting.md#prefabs),
[C#](scripting-csharp.md#prefabs) and [Lua](scripting-lua.md#prefabs).

## Particles

**GameObject > Effects** has fire, smoke, sparks, an explosion and rain, and an empty **Particle
System** to start your own. They play in the Scene without Play, and one that ends starts again while
it is selected.

- **Restart** and **Stop** only try it out. **Preset** changes all values to the ones of a ready effect.
- The field with **±** next to a number is how much it differs from particle to particle.
- **Color over the life** and **Size over the life** have a line for each step. Drag the percent to move
  it in time, and **Add** makes one in the largest gap.
- **Blend**: Add for light such as fire, Normal for smoke. **Brightness** above 1 glows.
- Turn on **Flat** for 2D. In the 2D view, new effects already have it.

![Fire, smoke, sparks, an explosion and rain](images/particles.png)

## Effects with parts

**GameObject > Effects > Big Explosion** has a flash, fire, a ring, sparks and smoke, each at its own
time. **Effect with Parts** is an empty one. Select it to see its **timeline** in the Inspector:

- Drag the middle of a bar to move it, and its right end to make it longer. Click a name to edit
  that part, and **Show the whole effect** goes back.
- **Add Part** makes a new light or particles, or takes an object that is already below the effect, such
  as a mesh or a sprite.
- A lamp and a sprite can fade in and out. A mesh and a sprite can grow or shrink.
- It plays again and again while it, or one of its parts, is selected. **Stop** shows all parts at once,
  to work on them, and **Restart** plays it again.
- Switch off **Play On Start** when a script starts it.

![The timeline of an explosion](images/effect.png)

## Sound

Drop `.wav`, `.mp3`, `.ogg` or `.flac` files on the editor, as with pictures. They go to the
folder that is open in the Project panel, or to `Assets/Sounds`.

- **Double-click** a sound in the Project panel to hear it, and again to stop it.
- **Drag it on an object**, and the object gets an **Audio Source** with this sound. In an empty place it
  makes a new object. **GameObject > Audio Source** makes an empty one.
- **3D Sound** makes it come from the object: the rings in the Scene show **Near**, up to where it is loud,
  and **Far**, where it is silent. Leave it off for music.
- On a part of an [effect](#effects-with-parts), the sound plays when the part starts.

Sounds of the game play only after **Play**. Move with the keys or a gamepad in the scene `sounds.scene` to
hear a radio get louder.

![A radio with a 3D sound](images/sound.png)

## Game UI

**GameObject > UI** adds texts, images, buttons, panels and layouts. You see them in the **Game** tab,
where you can also click and drag them.

![A menu, a health bar and an inventory made with layouts](images/ui-layout.png)

Players can also use a menu without the mouse: the arrow keys, the D-pad and the left stick go from button to
button, and Enter or `A` clicks. Switch off **Navigation** of a button that shows while the player moves.

A **Layout** puts everything below it in a row, a column or a grid. Create a button below it, and it gets
its place by itself.

- **Change the order:** drag an element over another one in the Game tab, or right-click it in the
  Hierarchy and choose **Move Up** or **Move Down**.
- **Fit** makes a text as big as its words, and a layout as big as what is in it.
- **Grow** lets an element take the space that is left in a row or a column.
- **Background:** give it the anchor **Stretch**. It fills the layout and is not arranged.

The scene `ui_layout.scene` shows all of it.

## Shaders

**Create > Shader** in the Project panel makes a `.shader` file. Its uniforms show as fields in the
Material component, and the picture changes when you save the file. If the shader has a mistake, the
Console shows the line.

Shared code goes in a `.glsl` file, and `#include "Shaders/Name.glsl"` puts it into a shader.

A **Screen Effect** component draws the shader of its object over the whole picture, for clouds and haze.
The [Rust guide](scripting.md#effects-over-the-whole-picture) has an example. Contrast, vignette, sun
shafts, lens flare and more are with the other effects of the scene in the Inspector.

![Water, a toon ball and lightning, all made with shader files](images/water.png)

## Graphics and style

- **Edit > Graphics Settings** has smooth edges, sharp textures, shadows, HDR, ambient occlusion, render
  scale and the frame limit. Finished games use the same settings, and scripts can change them.
- On a computer with two graphics cards, such as many laptops, choose one there. **Game Card** is for the
  finished game, and **Editor Card** for the editor, from the next time you open it. Below them is the
  card that draws now. It is the same choice as in the graphics settings of Windows, and what a player
  chose there for your game stays.
- **Edit > Edit Style** opens `style.json`: the colors and sizes of the editor. They change when you save
  the file.
