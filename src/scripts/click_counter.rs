use VOID::component::{Behaviour, ScriptContext};
use VOID::ui::UiText;

/// Put it on a button: its text shows how often it was clicked.
#[derive(Default, Behaviour)]
pub struct ClickCounter {
    pub clicks: i32,
}

impl Behaviour for ClickCounter {
    fn on_click(&mut self, ctx: &mut ScriptContext) {
        self.clicks += 1;
        let clicks = self.clicks;
        if let Some(text) = ctx.get_component_mut::<UiText>() {
            text.text = format!("Clicks: {clicks}");
        }
    }
}
