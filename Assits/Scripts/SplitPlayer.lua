-- Moves a player. The first one uses W A S D, the second one the arrow keys.
speed = 6
turn_speed = 120
second = false

function update(dt)
    local ahead, back, left, right = "W", "S", "A", "D"
    if second then
        ahead, back, left, right = "Up", "Down", "Left", "Right"
    end
    if input.is_key_down(left) then transform.rotation.y = transform.rotation.y + turn_speed * dt end
    if input.is_key_down(right) then transform.rotation.y = transform.rotation.y - turn_speed * dt end
    if input.is_key_down(ahead) then
        transform.position = transform.position + transform.forward * speed * dt
    end
    if input.is_key_down(back) then
        transform.position = transform.position - transform.forward * speed * dt
    end
end
