#version 330 core

in vec2 place;
out vec4 FragColor;

uniform sampler2D picture;
uniform vec2 pixel;         // of the picture that is read

// The shaders write colors for the screen. Light can only be added after this.
vec3 readLight(vec2 at, float exposure)
{
    vec3 color = texture(picture, at).rgb;
    // one wrong pixel must not spread over the whole glow
    if (any(isnan(color)))
        return vec3(0.0);
    return pow(clamp(color, 0.0, 8.0), vec3(2.2)) * exposure;
}

float brightest(vec3 color)
{
    return max(color.r, max(color.g, color.b));
}
