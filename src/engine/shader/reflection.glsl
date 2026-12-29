#version 330 core

// The engine adds this to every shader that has the line
// vec3 worldReflection(vec3 position, vec3 direction, float roughness);

uniform samplerCube skybox;

uniform int _ProbeCount = 0;
uniform samplerCube _Probe0;
uniform samplerCube _Probe1;
uniform samplerCube _Probe2;
uniform samplerCube _Probe3;
uniform mat4 _ProbeBox[4];      // from the world to a box with its sides at 1 and -1
uniform vec4 _ProbePlace[4];    // where the picture was taken, and how bright it is
uniform vec4 _ProbeEdge[4];     // how wide the soft side is, and 1 when the box is a room

// a rougher surface shows a smaller, blurred copy of the picture
// `spread` is how far the directions of two pixels are apart, so far balls do not flicker
float _blurOf(int size, float roughness, float spread)
{
    float width = float(size);
    float level = log2(max(width * max(roughness * roughness * 1.27, spread * 0.5), 1.0));
    return min(level, log2(width) - 1.0);
}

vec3 _readProbe(int index, vec3 direction, float roughness, float spread)
{
    if (index == 0)
        return textureLod(_Probe0, direction, _blurOf(textureSize(_Probe0, 0).x, roughness, spread)).rgb;
    if (index == 1)
        return textureLod(_Probe1, direction, _blurOf(textureSize(_Probe1, 0).x, roughness, spread)).rgb;
    if (index == 2)
        return textureLod(_Probe2, direction, _blurOf(textureSize(_Probe2, 0).x, roughness, spread)).rgb;
    return textureLod(_Probe3, direction, _blurOf(textureSize(_Probe3, 0).x, roughness, spread)).rgb;
}

// what a surface at this place sees in this direction, for calculations with light
vec3 worldReflection(vec3 position, vec3 direction, float roughness)
{
    float spread = max(length(dFdx(direction)), length(dFdy(direction)));
    vec3 light = vec3(0.0);
    float rest = 1.0;
    for (int index = 0; index < _ProbeCount && rest > 0.0; index++)
    {
        vec3 place = (_ProbeBox[index] * vec4(position, 1.0)).xyz;
        vec3 inside = 1.0 - abs(place);
        float edge = min(inside.x, min(inside.y, inside.z));
        if (edge <= 0.0)
            continue;
        vec3 look = direction;
        if (_ProbeEdge[index].y > 0.5)
        {
            // where the direction meets a wall of the room
            vec3 way = mat3(_ProbeBox[index]) * direction;
            way = mix(way, vec3(1e-6), lessThan(abs(way), vec3(1e-6)));
            vec3 walls = (sign(way) - place) / way;
            float distance = min(walls.x, min(walls.y, walls.z));
            look = position + direction * distance - _ProbePlace[index].xyz;
        }
        float part = rest * clamp(edge / max(_ProbeEdge[index].x, 0.0001), 0.0, 1.0);
        vec3 color = pow(max(_readProbe(index, look, roughness, spread), 0.0), vec3(2.2));
        light += color * _ProbePlace[index].w * part;
        rest -= part;
    }
    if (rest > 0.0)
    {
        float blur = _blurOf(textureSize(skybox, 0).x, roughness, spread);
        light += pow(textureLod(skybox, direction, blur).rgb, vec3(2.2)) * rest;
    }
    return light;
}
