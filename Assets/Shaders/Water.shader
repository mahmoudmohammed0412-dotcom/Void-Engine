// Water with waves, the reflection of the sky and foam. Use it on a flat Plane,
// and give the plane 60 or more Segments, so it can bend.
#blend alpha

#vertex
#version 330 core

layout(location = 0) in vec3 aPos;

out vec3 fragPos;
out vec2 waterPos;

uniform mat4 model;
uniform mat4 view;
uniform mat4 projection;
uniform float _Time;

uniform float waveHeight = 0.15;
uniform float waveLength = 6.0;
uniform float waveSpeed = 1.0;

// the same as in the fragment part: x and z are how steep the water is, y is its height
vec3 wave(vec2 p)
{
    vec3 result = vec3(0.0);
    float k = 6.2832 / max(waveLength, 0.01);
    float height = waveHeight * 0.5;
    float angle = 0.4;
    for (int i = 0; i < 4; i++)
    {
        vec2 direction = vec2(cos(angle), sin(angle));
        // long waves are faster, as on a real lake
        float phase = dot(direction, p) * k + _Time * waveSpeed * sqrt(9.8 * k);
        result.y += height * sin(phase);
        result.xz += direction * k * height * cos(phase);
        k *= 1.7;
        height *= 0.5;
        angle += 1.9;
    }
    return result;
}

void main()
{
    fragPos = vec3(model * vec4(aPos, 1.0));
    waterPos = fragPos.xz;
    fragPos.y += wave(waterPos).y;
    gl_Position = projection * view * vec4(fragPos, 1.0);
}

#fragment
#version 330 core

in vec3 fragPos;
in vec2 waterPos;

out vec4 FragColor;

uniform vec3 viewPos;
uniform vec3 lightPosition;
uniform vec3 lightColor;
uniform float lightIntensity;
uniform float _Time;
uniform samplerCube skybox;

uniform float waveHeight = 0.15;
uniform float waveLength = 6.0;
uniform float waveSpeed = 1.0;

uniform vec3 shallowColor = vec3(0.1, 0.55, 0.6);
uniform vec3 deepColor = vec3(0.02, 0.16, 0.28);
uniform float opacity = 0.75;     // looking straight down
uniform float ripples = 0.25;     // the small waves
uniform float reflection = 1.0;   // of the sky
uniform float sunSharpness = 250.0;
uniform float foam = 0.4;         // on the high waves

vec3 wave(vec2 p)
{
    vec3 result = vec3(0.0);
    float k = 6.2832 / max(waveLength, 0.01);
    float height = waveHeight * 0.5;
    float angle = 0.4;
    for (int i = 0; i < 4; i++)
    {
        vec2 direction = vec2(cos(angle), sin(angle));
        float phase = dot(direction, p) * k + _Time * waveSpeed * sqrt(9.8 * k);
        result.y += height * sin(phase);
        result.xz += direction * k * height * cos(phase);
        k *= 1.7;
        height *= 0.5;
        angle += 1.9;
    }
    return result;
}

float random(vec2 p)
{
    p = fract(p * vec2(0.1031, 0.1030));
    p += dot(p, p.yx + 33.33);
    return fract((p.x + p.y) * p.x);
}

float noise(vec2 p)
{
    vec2 cell = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(random(cell), random(cell + vec2(1.0, 0.0)), f.x),
               mix(random(cell + vec2(0.0, 1.0)), random(cell + vec2(1.0, 1.0)), f.x), f.y);
}

// two layers that move against each other never look like one picture that slides
float rippleHeight(vec2 p)
{
    float time = _Time * waveSpeed;
    return noise(p * 2.0 + time * vec2(0.6, 0.3)) + 0.5 * noise(p * 4.3 - time * vec2(0.5, 0.8));
}

vec3 toLinear(vec3 color)
{
    return pow(color, vec3(2.2));
}

void main()
{
    vec3 V = normalize(viewPos - fragPos);
    float distance = length(viewPos - fragPos);

    vec3 big = wave(waterPos);
    // far away the waves are smaller than a pixel and only flicker
    vec2 steep = big.xz / (1.0 + distance * 0.02);

    float small = ripples / (1.0 + distance * 0.06);
    float here = rippleHeight(waterPos);
    steep += small * vec2(rippleHeight(waterPos + vec2(0.1, 0.0)) - here,
                          rippleHeight(waterPos + vec2(0.0, 0.1)) - here) / 0.1 * 0.3;

    vec3 N = normalize(vec3(-steep.x, 1.0, -steep.y));
    if (viewPos.y < fragPos.y)
        N = -N;

    // water is a mirror from the side and a window from above
    float facing = max(dot(N, V), 0.0);
    float fresnel = 0.02 + 0.98 * pow(1.0 - facing, 5.0);

    vec3 L = normalize(lightPosition);
    vec3 light = lightColor * lightIntensity / 3.14159;
    float height = clamp(big.y / max(waveHeight, 0.001) + 0.5, 0.0, 1.0);
    vec3 body = mix(toLinear(deepColor), toLinear(shallowColor), 0.2 + 0.6 * height * facing);
    body *= 0.35 + 0.65 * light * max(dot(N, L), 0.0);

    vec3 R = reflect(-V, N);
    // a steep wave must not mirror the ground of the sky picture
    R.y = max(R.y, 0.0) + 0.2;
    vec3 sky = toLinear(texture(skybox, R).rgb);
    float mirror = clamp(fresnel * reflection, 0.0, 1.0);
    vec3 color = mix(body, sky, mirror);

    vec3 H = normalize(V + L);
    float sun = pow(max(dot(N, H), 0.0), max(sunSharpness, 1.0));
    color += light * sun * 1.5;

    float bubbles = noise(waterPos * 9.0 + _Time * 0.4) * noise(waterPos * 23.0 - _Time * 0.3);
    float white = foam * smoothstep(0.7, 1.1, height) * smoothstep(0.1, 0.6, bubbles);
    color = mix(color, vec3(0.9), clamp(white, 0.0, 1.0));

    float alpha = max(max(opacity, mirror), max(white, sun));
    FragColor = vec4(pow(color, vec3(1.0 / 2.2)), clamp(alpha, 0.0, 1.0));
}
