// The light of the scene on any object: shade, shine and a bright edge.
// Turn toon on for the look of a cartoon.

#vertex
#version 330 core

layout(location = 0) in vec3 aPos;
layout(location = 1) in vec2 aTex;
layout(location = 3) in vec3 aNormal;

out vec3 fragPos;
out vec3 normal;
out vec2 texCoord;

uniform mat4 model;
uniform mat4 view;
uniform mat4 projection;

void main()
{
    fragPos = vec3(model * vec4(aPos, 1.0));
    normal = mat3(transpose(inverse(model))) * aNormal;
    texCoord = aTex;
    gl_Position = projection * view * vec4(fragPos, 1.0);
}

#fragment
#version 330 core

in vec3 fragPos;
in vec3 normal;
in vec2 texCoord;

out vec4 FragColor;

uniform vec3 viewPos;
uniform vec3 lightPosition;
uniform vec3 lightColor;
uniform float lightIntensity;

uniform vec3 color = vec3(0.85, 0.45, 0.25);
uniform sampler2D mainMap;
uniform bool hasMainMap = false;

// on: a sun that is the same everywhere. off: a lamp that gets weaker with the distance
uniform bool isDirectional = true;
uniform float lightRange = 20.0;

uniform vec3 skyColor = vec3(0.45, 0.55, 0.7);       // the light from above
uniform vec3 groundColor = vec3(0.25, 0.22, 0.2);    // and from below
uniform float ambient = 0.4;

uniform float shine = 0.5;
uniform float shineSharpness = 48.0;

uniform vec3 rimColor = vec3(0.6, 0.8, 1.0);
uniform float rim = 0.25;

uniform bool toon = false;
uniform float toonSteps = 3.0;

// the engine has this function: 1 is in the light, 0 is in the shadow
float lightShadow(vec3 position, vec3 normal);
// and these, for the lamps in the scene
vec3 lampLight(vec3 position, vec3 normal);
vec3 lampShine(vec3 position, vec3 normal, vec3 toEye, float sharpness);

vec3 toLinear(vec3 value)
{
    return pow(value, vec3(2.2));
}

void main()
{
    vec3 base = toLinear(color);
    if (hasMainMap)
        base *= toLinear(texture(mainMap, texCoord).rgb);

    vec3 N = normalize(normal);
    vec3 V = normalize(viewPos - fragPos);
    vec3 toLight = isDirectional ? lightPosition : lightPosition - fragPos;
    vec3 L = normalize(toLight);

    float fade = 1.0;
    if (!isDirectional)
    {
        float part = clamp(1.0 - length(toLight) / max(lightRange, 0.01), 0.0, 1.0);
        fade = part * part;
    }

    float diffuse = max(dot(N, L), 0.0);
    // only a sun has shadows
    float shadow = isDirectional ? lightShadow(fragPos, N) : 1.0;
    // Blinn-Phong. No shine on the side that the light does not reach
    float specular = pow(max(dot(N, normalize(V + L)), 0.0), max(shineSharpness, 1.0));
    specular *= shine * smoothstep(0.0, 0.1, diffuse);
    float edge = pow(1.0 - max(dot(N, V), 0.0), 3.0) * rim;

    if (toon)
    {
        float steps = max(floor(toonSteps), 1.0);
        diffuse = ceil(diffuse * steps) / steps;
        specular = shine * step(0.5 * shine, specular);
        edge = rim * step(0.35 * rim, edge);
    }

    vec3 light = lightColor * lightIntensity / 3.14159 * fade;
    vec3 around = mix(toLinear(groundColor), toLinear(skyColor), N.y * 0.5 + 0.5) * ambient;
    vec3 result = base * (around + light * diffuse * shadow) + light * specular * shadow + toLinear(rimColor) * edge;
    result += base * lampLight(fragPos, N) + lampShine(fragPos, N, V, shineSharpness) * shine;
    FragColor = vec4(pow(result, vec3(1.0 / 2.2)), 1.0);
}
