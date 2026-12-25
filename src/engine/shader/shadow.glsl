#version 330 core

// The engine adds this to every shader that has the line
// float lightShadow(vec3 position, vec3 normal);

uniform sampler2DArrayShadow _ShadowMap;
uniform mat4 _ShadowMatrix[3];
uniform vec3 _ShadowPixel;              // how wide a pixel of each map is in the world
uniform vec3 _ShadowSun;                // the direction to the light
uniform float _ShadowStrength = 0.0;    // 0 when there are no shadows

float _shadowRead(int index, vec3 place)
{
    vec2 pixel = 1.0 / vec2(textureSize(_ShadowMap, 0).xy);
    float light = 0.0;
    for (int x = -1; x <= 1; x++)
        for (int y = -1; y <= 1; y++)
            light += texture(_ShadowMap, vec4(place.xy + vec2(x, y) * pixel, index, place.z));
    return light / 9.0;
}

// 1 is in the light, 0 is in the shadow
float lightShadow(vec3 position, vec3 normal)
{
    if (_ShadowStrength <= 0.0)
        return 1.0;

    // a little away from the surface, or it throws a shadow on itself
    float slope = 1.0 - clamp(dot(normal, _ShadowSun), 0.0, 1.0);
    vec3 away = normal * (1.0 + 2.0 * slope);

    float light = 0.0;
    float rest = 1.0;
    for (int index = 0; index < 3 && rest > 0.0; index++)
    {
        vec3 place = (_ShadowMatrix[index] * vec4(position + away * _ShadowPixel[index], 1.0)).xyz;
        vec3 edge = min(place, 1.0 - place);
        if (min(edge.x, min(edge.y, edge.z)) <= 0.0)
            continue;
        // soft into the next map, and at the end of the last one
        float part = rest * clamp(min(edge.x, edge.y) * 12.0, 0.0, 1.0);
        light += part * _shadowRead(index, place);
        rest -= part;
    }
    return mix(1.0, light + rest, _ShadowStrength);
}
