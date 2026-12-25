/// Which keys or mouse buttons are down in this frame and in the last one.
pub(super) struct Buttons<const N: usize> {
    down: [bool; N],
    last: [bool; N],
    /// These go up when the frame ends.
    late: [bool; N],
}

impl<const N: usize> Default for Buttons<N> {
    fn default() -> Self {
        Self { down: [false; N], last: [false; N], late: [false; N] }
    }
}

impl<const N: usize> Buttons<N> {
    /// GLFW sends -1 for unknown keys, they are ignored.
    pub fn set(&mut self, button: i32, down: bool) {
        let Some(index) = usize::try_from(button).ok().filter(|index| *index < N) else { return };
        // in a slow frame a quick Ctrl+Z starts and ends before anybody looks
        let any_pressed = (0..N).any(|other| self.is_pressed(other));
        self.late[index] = !down && any_pressed && self.down[index];
        if !self.late[index] {
            self.down[index] = down;
        }
    }

    /// Starts the next frame.
    pub fn update(&mut self) {
        self.last = self.down;
        for (down, late) in self.down.iter_mut().zip(&mut self.late) {
            *down &= !std::mem::take(late);
        }
    }

    pub fn release_all(&mut self) {
        self.down = [false; N];
        self.late = [false; N];
    }

    pub fn is_down(&self, index: usize) -> bool {
        self.down[index]
    }

    pub fn is_pressed(&self, index: usize) -> bool {
        self.down[index] && !self.last[index]
    }

    pub fn is_released(&self, index: usize) -> bool {
        !self.down[index] && self.last[index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_tap_is_not_lost() {
        let (control, z) = (0, 1);
        let mut buttons = Buttons::<2>::default();
        buttons.set(control, true);
        buttons.update();
        // all of it in one slow frame
        buttons.set(z as i32, true);
        buttons.set(z as i32, false);
        buttons.set(control, false);
        assert!(buttons.is_pressed(z) && buttons.is_down(control as usize));
        buttons.update();
        assert!(buttons.is_released(z) && buttons.is_released(control as usize));
        buttons.update();
        assert!(!buttons.is_down(z) && !buttons.is_released(z));
    }

    #[test]
    fn a_normal_release_is_at_once() {
        let mut buttons = Buttons::<2>::default();
        buttons.set(0, true);
        buttons.update();
        assert!(buttons.is_down(0) && !buttons.is_pressed(0));
        buttons.set(0, false);
        assert!(buttons.is_released(0));
        buttons.set(-1, true);
        buttons.set(9, true);
        assert!(!buttons.is_down(1));
    }
}
