-- What touches this object gets another color.
touch_color = vec3(1, 0, 0)

function on_collision_enter(other)
    local material = other:get("Material")
    if material then
        material:set("color", touch_color)
    end
end
