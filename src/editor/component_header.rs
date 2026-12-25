use imgui::{
    Direction, DragDropFlags, MouseButton, StyleColor, StyleStackToken, StyleVar, Ui, sys,
};

use super::icons::{self, Icon};
use super::style::{self, px};
use super::{motion, widgets};
use VOID::imgui::{push_bold, visual};

/// The popup that the button on the right and a right click open. The caller draws it.
pub(super) const MENU: &str = "component menu";
const PAYLOAD: &str = "EDITOR_COMPONENT";

/// The title of a component: a line over the whole Inspector.
pub(super) struct ComponentHeader<'a> {
    pub icon: Icon,
    pub name: &'a str,
    /// The switch. None when the component is always on.
    pub enabled: Option<bool>,
    pub has_menu: bool,
    /// Its place in the list, when it can be dragged to another one.
    pub index: Option<usize>,
}

pub(super) struct HeaderEvents {
    pub open: bool,
    /// The user used the switch.
    pub enabled: Option<bool>,
    /// The place of the component that was dropped on this one.
    pub dropped: Option<usize>,
}

impl ComponentHeader<'_> {
    /// The widgets below it must have the same id around them.
    pub fn draw(&self, ui: &Ui) -> HeaderEvents {
        let colors = style::get().colors;
        let [_, spacing] = unsafe { ui.style() }.item_spacing;
        let height = px(style::get().panels.header);
        let [x, y] = ui.cursor_screen_pos();
        let width = ui.content_region_avail()[0].max(1.0);
        let after = ui.cursor_pos()[1] + height + spacing;
        let left = ui.cursor_pos()[0];
        let side = unsafe { ui.style() }.window_padding[0];

        let (storage, open_id) = (unsafe { sys::igGetStateStorage() }, motion::id("open"));
        let mut open = unsafe { sys::ImGuiStorage_GetBool(storage, open_id, true) };
        if button_under(ui, "header", [width, height]) {
            open = !open;
            unsafe { sys::ImGuiStorage_SetBool(storage, open_id, open) };
        }
        let hovered = ui.is_item_hovered();
        let dropped = self.drag(ui);
        if self.has_menu && hovered && ui.is_mouse_clicked(MouseButton::Right) {
            ui.open_popup(MENU);
        }
        // the switch and the menu button are on top of it
        unsafe { sys::igSetItemAllowOverlap() };

        let part = motion::track(ui, motion::id("hover"), hovered);
        let color = motion::mix(colors.header.array(), colors.header_hovered.array(), part);
        {
            // only one draw list can be open
            let list = ui.get_window_draw_list();
            list.add_rect([x - side, y], [x + width + side, y + height], color)
                .filled(true)
                .build();
            list.add_line([x - side, y], [x + width + side, y], colors.background.array()).build();
        }

        let direction = if open { Direction::Down } else { Direction::Right };
        draw_arrow(ui, [x - px(2.0), y], height, direction);
        let mut place = x + px(15.0);
        let alpha = if self.enabled == Some(false) { 0.45 } else { 1.0 };
        icons::draw_between(ui, self.icon, place, y, y + height, alpha);
        place += icons::space();

        let mut enabled = None;
        if let Some(mut value) = self.enabled {
            // smaller than the other switches
            let _padding = ui.push_style_var(StyleVar::FramePadding([0.0, 0.0]));
            let size = ui.frame_height();
            ui.set_cursor_screen_pos([place, y + ((height - size) / 2.0).round()]);
            if ui.checkbox("##enabled", &mut value) {
                enabled = Some(value);
            }
            place += size + px(6.0);
        }

        let menu = if self.has_menu { px(22.0) } else { 0.0 };
        {
            let _bold = push_bold(ui);
            let text = widgets::fitted(ui, self.name, x + width - menu - place);
            let color = if alpha < 1.0 { colors.quiet_text } else { colors.text };
            let top = y + ((height - ui.text_line_height()) / 2.0).round();
            ui.get_window_draw_list().add_text([place, top], color.array(), visual(&text));
        }
        if self.has_menu {
            self.draw_menu_button(ui, [x + width - menu + px(4.0), y], [menu, height]);
        }
        ui.set_cursor_pos([left, after]);
        HeaderEvents { open, enabled, dropped }
    }

    fn drag(&self, ui: &Ui) -> Option<usize> {
        let index = self.index?;
        if let Some(tooltip) = ui.drag_drop_source_config(PAYLOAD).begin_payload(index) {
            ui.text(self.name);
            tooltip.end();
        }
        let target = ui.drag_drop_target()?;
        let payload = target.accept_payload::<usize, _>(PAYLOAD, DragDropFlags::empty())?;
        payload.ok().map(|payload| payload.data)
    }

    /// Three dots.
    fn draw_menu_button(&self, ui: &Ui, corner: [f32; 2], size: [f32; 2]) {
        ui.set_cursor_screen_pos(corner);
        if ui.invisible_button("menu", size) {
            ui.open_popup(MENU);
        }
        widgets::help(ui, "Reset, copy, paste, move or remove");
        let part = motion::track(ui, motion::id("menu"), ui.is_item_hovered());
        let colors = style::get().colors;
        let color = motion::mix(colors.quiet_text.array(), colors.text.array(), part);
        let list = ui.get_window_draw_list();
        let center = [corner[0] + size[0] / 2.0, corner[1] + size[1] / 2.0];
        for dot in [-1.0, 0.0, 1.0] {
            let place = [center[0], center[1] + dot * px(4.5)];
            list.add_circle(place, px(3.0) / 2.0, color).filled(true).build();
        }
    }
}

/// An invisible button that leaves the mouse to the widgets on top of it.
fn button_under(ui: &Ui, name: &str, [width, height]: [f32; 2]) -> bool {
    let _id = ui.push_id(name);
    let flags = sys::ImGuiButtonFlags_AllowItemOverlap as i32;
    let size = sys::ImVec2::new(width, height);
    unsafe { sys::igInvisibleButton(c"##button".as_ptr(), size, flags) }
}

/// Of the same size as in the Hierarchy.
pub(super) fn draw_arrow(ui: &Ui, [x, y]: [f32; 2], height: f32, direction: Direction) {
    let color = imgui::ImColor32::from(ui.style_color(StyleColor::TextDisabled)).to_bits();
    let scale = 0.75;
    // the arrow is in the middle of a letter that is `scale` times as high
    let y = y + (height - ui.current_font_size() * scale) / 2.0;
    unsafe {
        let place = sys::ImVec2::new(x, y.round());
        sys::igRenderArrow(sys::igGetWindowDrawList(), place, color, direction as i32, scale);
    }
}

/// The widgets of a component appear softly after it was opened.
pub(super) fn body<'ui>(ui: &'ui Ui) -> StyleStackToken<'ui> {
    let id = motion::id("body");
    let part = motion::track(ui, id, true);
    let alpha = unsafe { ui.style() }.alpha;
    ui.push_style_var(StyleVar::Alpha(alpha * part.max(0.05)))
}

/// Call it while the component is closed, so the next time starts from the beginning.
pub(super) fn no_body(ui: &Ui) {
    motion::track(ui, motion::id("body"), false);
}
