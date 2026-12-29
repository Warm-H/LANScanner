use ui::widgets::dropdown::MENU_GAP;

pub(super) const TITLEBAR_HEIGHT: f32 = 50.0;
pub(super) const CONTENT_TOP_PADDING: f32 = 18.0;
pub(super) const CONTENT_SIDE_PADDING: f32 = 24.0;
pub(super) const CONTENT_BOTTOM_PADDING: f32 = 16.0;
pub(super) const SCAN_CARD_PADDING: f32 = 18.0;
pub(super) const HERO_WIDTH: f32 = 248.0;
pub(super) const HERO_GAP: f32 = 20.0;
pub(super) const FIELD_LABEL_HEIGHT: f32 = 14.0;
pub(super) const FIELD_LABEL_GAP: f32 = 4.0;
pub(super) const FIELD_HEIGHT: f32 = 40.0;
pub(super) const FIELD_ROW_GAP: f32 = 10.0;
const NETWORK_MENU_WIDTH: f32 = 260.0;
const CREDENTIAL_MENU_WIDTH: f32 = 240.0;

fn form_left() -> f32 {
    CONTENT_SIDE_PADDING + SCAN_CARD_PADDING + HERO_WIDTH + HERO_GAP
}

fn scan_card_top() -> f32 {
    TITLEBAR_HEIGHT + CONTENT_TOP_PADDING
}

fn field_row_height() -> f32 {
    FIELD_LABEL_HEIGHT + FIELD_LABEL_GAP + FIELD_HEIGHT
}

pub(super) fn scan_dropdown_left() -> f32 {
    form_left()
}

pub(super) fn scan_dropdown_top() -> f32 {
    scan_card_top() + SCAN_CARD_PADDING + field_row_height() + MENU_GAP
}

pub(super) fn scan_dropdown_width() -> f32 {
    NETWORK_MENU_WIDTH
}

pub(super) fn credential_dropdown_left() -> f32 {
    form_left()
}

pub(super) fn credential_dropdown_top() -> f32 {
    scan_card_top()
        + SCAN_CARD_PADDING
        + field_row_height()
        + FIELD_ROW_GAP
        + field_row_height()
        + MENU_GAP
}

pub(super) fn credential_dropdown_width() -> f32 {
    CREDENTIAL_MENU_WIDTH
}
