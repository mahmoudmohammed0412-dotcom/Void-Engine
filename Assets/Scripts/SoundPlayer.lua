-- Moves with WASD, the arrows or the left stick, and jumps with Space or A.
-- The camera goes with it, because the camera hears the sounds.
speed = 6

local height = 0
local fall = 0

function start()
    height = transform.position.y
end

function update(dt)
    local stick = gamepad.left_stick()
    local x, z = stick.x, -stick.y
    if input.is_key_down("D") or input.is_key_down("Right") then x = x + 1 end
    if input.is_key_down("A") or input.is_key_down("Left") then x = x - 1 end
    if input.is_key_down("S") or input.is_key_down("Down") then z = z + 1 end
    if input.is_key_down("W") or input.is_key_down("Up") then z = z - 1 end

    local on_ground = transform.position.y <= height
    if on_ground and (input.is_key_pressed("Space") or gamepad.is_button_pressed("A")) then
        fall = 6
        audio.play("Sounds/jump.wav", 0.6)
    end
    fall = fall - 15 * dt
    local y = math.max(transform.position.y + fall * dt, height)
    if y == height then fall = 0 end
    transform.position = vec3(transform.position.x + x * speed * dt, y, transform.position.z + z * speed * dt)
    camera.position = vec3(transform.position.x, 3.2, transform.position.z + 8)
end
