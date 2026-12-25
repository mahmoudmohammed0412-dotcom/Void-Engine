use VOID::scene_file::SceneData;

const LIMIT: usize = 100;

/// The states of the scene, for undo and redo.
pub(super) struct History {
    undo: Vec<SceneData>,
    redo: Vec<SceneData>,
    current: SceneData,
    saved: SceneData,
    /// The current scene is not the saved one. Comparing big scenes in every frame is slow.
    has_changes: bool,
}

impl History {
    /// Starts from a scene that has nothing to save.
    pub fn new(current: SceneData) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            saved: current.clone(),
            current,
            has_changes: false,
        }
    }

    /// Adds a step when something is different.
    pub fn commit(&mut self, mut data: SceneData) {
        if data == self.current {
            return;
        }
        data.share_objects(&self.current);
        self.undo.push(std::mem::replace(&mut self.current, data));
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.compare();
    }

    pub fn current(&self) -> &SceneData {
        &self.current
    }

    pub fn undo(&mut self) -> Option<&SceneData> {
        let data = self.undo.pop()?;
        self.redo.push(std::mem::replace(&mut self.current, data));
        self.compare();
        Some(&self.current)
    }

    pub fn redo(&mut self) -> Option<&SceneData> {
        let data = self.redo.pop()?;
        self.undo.push(std::mem::replace(&mut self.current, data));
        self.compare();
        Some(&self.current)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The scripts have changed, so the same scene has other fields. It is not a step.
    pub fn replace_current(&mut self, data: SceneData) {
        if !self.has_changes() {
            self.saved = data.clone();
        }
        self.current = data;
        self.compare();
    }

    /// A file has moved, so every step must name the new place. It is not a step.
    pub fn update(&mut self, change: impl Fn(&SceneData) -> Option<SceneData>) {
        let steps = self.undo.iter_mut().chain([&mut self.current]).chain(&mut self.redo);
        let mut last: Option<SceneData> = None;
        for step in steps.chain([&mut self.saved]) {
            if let Some(mut data) = change(step) {
                if let Some(last) = &last {
                    data.share_objects(last);
                }
                *step = data;
            }
            last = Some(step.clone());
        }
        self.compare();
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.current.clone();
        self.has_changes = false;
    }

    pub fn has_changes(&self) -> bool {
        self.has_changes
    }

    fn compare(&mut self) {
        self.has_changes = self.current != self.saved;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty scene with a light of this brightness.
    fn example(intensity: f32) -> SceneData {
        let json = serde_json::json!({ "objects": [], "light": {
            "position": [0.1, 5.0, 3.0], "rotation": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0],
            "color": [1.0, 1.0, 1.0], "intensity": intensity,
        }});
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn undo_and_redo_walk_the_steps() {
        let [a, b, c] = [1.0, 2.0, 3.0].map(example);
        let mut history = History::new(a.clone());
        history.commit(a.clone());
        assert!(!history.can_undo() && !history.has_changes());

        history.commit(b.clone());
        history.mark_saved();
        history.commit(c.clone());
        assert_eq!(history.undo(), Some(&b));
        assert!(!history.has_changes());
        assert_eq!(history.undo(), Some(&a));
        assert_eq!(history.undo(), None);
        assert_eq!(history.redo(), Some(&b));

        // a new change forgets what was undone
        history.commit(a);
        assert!(!history.can_redo() && history.has_changes());
        assert_eq!(history.undo(), Some(&b));
    }

    #[test]
    fn new_scripts_do_not_make_a_scene_unsaved() {
        let [a, b, c] = [1.0, 2.0, 3.0].map(example);
        let mut history = History::new(a.clone());
        history.replace_current(b.clone());
        assert!(!history.has_changes() && !history.can_undo());

        history.commit(c.clone());
        history.replace_current(a.clone());
        assert!(history.has_changes());
        assert_eq!(history.undo(), Some(&b));
    }
}
