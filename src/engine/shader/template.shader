#vertex
#version 330 core

layout(location = 0) in vec3 aPos;
layout(location = 1) in vec2 aTex;
layout(location = 2) in vec3 aColor;
layout(location = 3) in vec3 aNormal;

out vec3 fragPos;
out vec3 normal;
out vec2 texCoord;

// the engine fills these, and also _Time, viewPos, lightPosition, lightColor and lightIntensity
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

// every other uniform shows in the Inspector, with this value at the start
uniform vec3 color = vec3(0.2, 0.6, 0.9);
uniform float ambient = 0.25;

// picking a texture for mainMap turns hasMainMap on
uniform sampler2D mainMap;
uniform bool hasMainMap = false;

uniform vec3 lightPosition;
uniform vec3 lightColor;

// the engine has this function: 1 is in the light, 0 is in the shadow
float lightShadow(vec3 position, vec3 normal);
// and this one, for the lamps in the scene
vec3 lampLight(vec3 position, vec3 normal);

void main()
{
    vec3 base = color;
    if (hasMainMap)
        base *= texture(mainMap, texCoord).rgb;

    vec3 N = normalize(normal);
    float light = max(dot(N, normalize(lightPosition)), 0.0) * lightShadow(fragPos, N);
    FragColor = vec4(base * (ambient + light * lightColor + lampLight(fragPos, N)), 1.0);
}
