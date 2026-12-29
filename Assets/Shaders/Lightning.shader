// Electric bolts that glow. Use it on a Plane: it stands up and always turns to the camera.
// Scale X of the object is how wide it is, and scale Z how high.
#blend alpha

#vertex
#version 330 core

layout(location = 0) in vec3 aPos;
layout(location = 1) in vec2 aTex;

out vec2 texCoord;

uniform mat4 model;
uniform mat4 view;
uniform mat4 projection;
uniform vec3 viewPos;

uniform bool faceCamera = true;

void main()
{
    texCoord = aTex;
    vec4 position = model * vec4(aPos, 1.0);
    if (faceCamera)
    {
        vec3 center = model[3].xyz;
        // the last part keeps it valid when the camera is exactly above
        vec3 side = normalize(cross(vec3(0.0, 1.0, 0.0), viewPos - center) + vec3(1e-5, 0.0, 0.0));
        position.xyz = center + side * aPos.x * length(model[0].xyz)
                     - vec3(0.0, 1.0, 0.0) * aPos.z * length(model[2].xyz);
    }
    gl_Position = projection * view * position;
}

#fragment
#version 330 core

in vec2 texCoord;

out vec4 FragColor;

uniform float _Time;

uniform vec3 color = vec3(0.3, 0.45, 1.0);
uniform float brightness = 1.5;
uniform float glow = 1.0;           // the light around it, when HDR is on
uniform float bolts = 3.0;          // 1 to 8
uniform float thickness = 0.012;
uniform float jagged = 0.3;         // how far it leaves the straight line
uniform float speed = 12.0;         // new shapes in a second
uniform float flicker = 0.6;        // 0 is always on

float random(float n)
{
    return fract(sin(n * 127.1) * 43758.5453);
}

// straight lines between random points give the sharp corners of a bolt
float zigzag(float x, float seed)
{
    float cell = floor(x);
    return mix(random(cell + seed), random(cell + 1.0 + seed), fract(x)) * 2.0 - 1.0;
}

float path(float y, float seed)
{
    float x = 0.0;
    float size = 0.5;
    float scale = 5.0;
    for (int i = 0; i < 4; i++)
    {
        x += zigzag(y * scale, seed + float(i) * 17.0) * size;
        size *= 0.5;
        scale *= 2.1;
    }
    return x;
}

void main()
{
    float frame = floor(_Time * speed);
    float light = 0.0;
    int count = int(clamp(bolts, 1.0, 8.0));
    for (int i = 0; i < count; i++)
    {
        float seed = mod(frame, 512.0) * 3.7 + float(i) * 91.3;
        // both ends stay at the same place
        float loose = sin(texCoord.y * 3.14159);
        float x = 0.5 + path(texCoord.y, seed) * jagged * loose;
        // the first bolt is the strongest
        float strength = i == 0 ? 1.0 : 0.45;
        strength *= 1.0 - flicker * random(seed + 5.0);
        light += strength * max(thickness, 0.0) / (abs(texCoord.x - x) + 0.002);
    }

    // the glow ends before the edge of the plane
    vec2 border = smoothstep(0.0, 0.2, texCoord) * smoothstep(0.0, 0.2, 1.0 - texCoord);
    light *= border.x * smoothstep(0.0, 0.02, texCoord.y) * smoothstep(0.0, 0.02, 1.0 - texCoord.y);
    light = max(light - 0.02, 0.0) * brightness;

    // the middle is so bright that it is white
    float middle = smoothstep(0.6, 1.8, light);
    // brighter than white glows
    vec3 bolt = mix(color, vec3(1.0), middle) * (1.0 + glow * middle);
    FragColor = vec4(bolt, clamp(light, 0.0, 1.0));
}
