use ui::widgets::dropdown::MENU_GAP;

pub(super) const SIDEBAR_WIDTH: f32 = 57.0;
pub(super) const TITLEBAR_HEIGHT: f32 = 42.0;
pub(super) const CONTENT_TOP_PADDING: f32 = 16.0;
pub(super) const CONTENT_SIDE_PADDING: f32 = 20.0;
pub(super) const CONTENT_BOTTOM_PADDING: f32 = 14.0;
pub(super) const PAGE_HEADER_HEIGHT: f32 = 30.0;
pub(super) const PAGE_HEADER_GAP: f32 = 12.0;
pub(super) const SCAN_CARD_PADDING: f32 = 14.0;
pub(super) const FIELD_LABEL_HEIGHT: f32 = 14.0;
pub(super) const FIELD_LABEL_GAP: f32 = 4.0;
pub(super) const FIELD_HEIGHT: f32 = 38.0;
pub(super) const CARD_ROW_SPACING: f32 = 10.0;
pub(super) const NETWORK_MENU_WIDTH: f32 = 260.0;
pub(super) const CREDENTIAL_MENU_WIDTH: f32 = 220.0;

fn scan_card_left() -> f32 {
    SIDEBAR_WIDTH + CONTENT_SIDE_PADDING + SCAN_CARD_PADDING
}

fn scan_card_top() -> f32 {
    TITLEBAR_HEIGHT + CONTENT_TOP_PADDING + PAGE_HEADER_HEIGHT + PAGE_HEADER_GAP
}

fn field_row_height() -> f32 {
    FIELD_LABEL_HEIGHT + FIELD_LABEL_GAP + FIELD_HEIGHT
}

pub(super) fn scan_dropdown_left() -> f32 {
    scan_card_left()
}

pub(super) fn scan_dropdown_top() -> f32 {
    scan_card_top() + SCAN_CARD_PADDING + field_row_height() + MENU_GAP
}

pub(super) fn scan_dropdown_width() -> f32 {
    NETWORK_MENU_WIDTH
}

pub(super) fn credential_dropdown_left() -> f32 {
    scan_card_left()
}

pub(super) fn credential_dropdown_top() -> f32 {
    scan_card_top()
        + SCAN_CARD_PADDING
        + field_row_height()
        + CARD_ROW_SPACING
        + field_row_height()
        + MENU_GAP
}

pub(super) fn credential_dropdown_width() -> f32 {
    CREDENTIAL_MENU_WIDTH
}
