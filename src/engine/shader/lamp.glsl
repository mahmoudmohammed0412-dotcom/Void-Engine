#version 330 core

// The engine adds this to every shader that has one of the lines
// vec3 lampLight(vec3 position, vec3 normal);
// vec3 lampShine(vec3 position, vec3 normal, vec3 toEye, float sharpness);

uniform int _LampCount = 0;
uniform vec3 _GlobalLight = vec3(0.0); // everywhere in the world, also in the shadows
uniform vec4 _LampPlace[32];    // the position and the range
uniform vec4 _LampColor[32];    // the color, and how fast the edge of the cone fades
uniform vec4 _LampFront[32];    // where it looks, and the cosine at the edge of the cone
uniform vec4 _LampShadow[32];   // the map or -1, how dark it is, how wide a pixel is 1 unit away

uniform sampler2DArrayShadow _SpotMap;
uniform mat4 _SpotMatrix[8];

// lampLight and lampShine ask for the same shadows, so the second one gets them for free
vec3 _spotPlace = vec3(0.0);
float _spotLight[8] = float[8](-1.0, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0);

float _spotRead(int map, vec4 shadow, vec3 position, vec3 normal, vec3 toLamp, float distance)
{
    // a little away from the surface, or it throws a shadow on itself
    float slope = 1.0 - clamp(dot(normal, toLamp), 0.0, 1.0);
    vec3 away = normal * (1.0 + 2.0 * slope) * shadow.z * distance;
    vec4 place = _SpotMatrix[map] * vec4(position + away, 1.0);
    place.xyz /= max(place.w, 0.0001);
    // closer to the lamp than anything that throws a shadow
    if (place.z <= 0.0 || place.z >= 1.0)
        return 1.0;
    vec2 pixel = 1.0 / vec2(textureSize(_SpotMap, 0).xy);
    float light = 0.0;
    for (int x = -1; x <= 1; x++)
        for (int y = -1; y <= 1; y++)
            light += texture(_SpotMap, vec4(place.xy + vec2(x, y) * pixel, map, place.z));
    return mix(1.0, light / 9.0, shadow.y);
}

// 1 is in the light of the lamp, 0 is in the shadow
float _lampShadow(int index, vec3 position, vec3 normal, vec3 toLamp)
{
    vec4 shadow = _LampShadow[index];
    int map = int(shadow.x);
    if (map < 0)
        return 1.0;
    if (_spotPlace != position)
    {
        _spotPlace = position;
        for (int other = 0; other < 8; other++)
            _spotLight[other] = -1.0;
    }
    if (_spotLight[map] < 0.0)
    {
        float distance = length(_LampPlace[index].xyz - position);
        _spotLight[map] = _spotRead(map, shadow, position, normal, toLamp, distance);
    }
    return _spotLight[map];
}

// How much light of one lamp gets to a place, and the direction to the lamp
float _lampReach(int index, vec3 position, out vec3 toLamp)
{
    vec3 way = _LampPlace[index].xyz - position;
    float part = dot(way, way) / (_LampPlace[index].w * _LampPlace[index].w);
    if (part >= 1.0)
        return 0.0;
    toLamp = way / max(length(way), 0.0001);
    float cone = (dot(_LampFront[index].xyz, -toLamp) - _LampFront[index].w) * _LampColor[index].w;
    cone = clamp(cone, 0.0, 1.0);
    return (1.0 - part) * (1.0 - part) * cone * cone;
}

// the light of all the lamps on a surface, and of the world
vec3 lampLight(vec3 position, vec3 normal)
{
    vec3 light = _GlobalLight;
    vec3 toLamp = normal;
    for (int index = 0; index < _LampCount; index++)
    {
        float reach = _lampReach(index, position, toLamp);
        float facing = dot(normal, toLamp);
        if (reach <= 0.0 || facing <= 0.0)
            continue;
        reach *= _lampShadow(index, position, normal, toLamp);
        light += _LampColor[index].rgb * reach * facing;
    }
    return light;
}

// the bright spots of the lamps on a shiny surface
vec3 lampShine(vec3 position, vec3 normal, vec3 toEye, float sharpness)
{
    vec3 light = vec3(0.0);
    vec3 toLamp = normal;
    for (int index = 0; index < _LampCount; index++)
    {
        float reach = _lampReach(index, position, toLamp);
        float facing = dot(normal, toLamp);
        if (reach <= 0.0 || facing <= 0.0)
            continue;
        reach *= _lampShadow(index, position, normal, toLamp);
        vec3 middle = normalize(toLamp + toEye);
        float shine = pow(max(dot(normal, middle), 0.0001), max(sharpness, 1.0));
        light += _LampColor[index].rgb * reach * shine * smoothstep(0.0, 0.1, facing);
    }
    return light;
}
