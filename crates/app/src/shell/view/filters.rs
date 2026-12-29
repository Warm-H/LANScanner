use iced::widget::{Space, button, container, row, text};
use iced::{Alignment, Element, Length, Theme, border};
use ui::theme::{self, AppLanguage, colors, fonts};

use crate::message::Message;

use super::super::{ScanResultFilter, ShellApp};
use super::style::{accent, accent_soft, is_dark, surface, surface_soft, text_muted, text_strong};

pub(super) fn scan_result_filter_controls(app: &ShellApp) -> Element<'_, Message> {
    if !app.has_scanned {
        return Space::new()
            .width(Length::Shrink)
            .height(Length::Shrink)
            .into();
    }

    let lang = app.app_language;
    let all_active = matches!(
        app.scan_result_filter,
        ScanResultFilter::AllOnline | ScanResultFilter::SshReady
    );

    container(
        row![
            filter_button(
                localized(lang, "全部", "All"),
                all_active,
                Message::ShowAllOnlineResults,
            ),
            filter_button(
                localized(lang, "SSH", "SSH"),
                app.scan_result_filter == ScanResultFilter::SshReady,
                Message::ShowSshReadyResults,
            ),
            filter_button(
                localized(lang, "验证成功", "Verified"),
                app.scan_result_filter == ScanResultFilter::Verified,
                Message::ShowVerifiedResults,
            ),
            filter_button(
                localized(lang, "失败", "Failed"),
                app.scan_result_filter == ScanResultFilter::Failed,
                Message::ShowFailedResults,
            ),
        ]
        .spacing(2)
        .align_y(Alignment::Center),
    )
    .padding(3)
    .style(|theme: &Theme| {
        container::Style::default()
            .background(surface_soft(theme))
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(12),
            })
    })
    .into()
}

fn filter_button<'a>(
    label: &'static str,
    is_active: bool,
    message: Message,
) -> Element<'a, Message> {
    button(
        text(label)
            .size(11)
            .font(if is_active {
                fonts::semibold()
            } else {
                fonts::body()
            })
            .wrapping(iced::widget::text::Wrapping::None)
            .style(move |theme: &Theme| {
                if is_active {
                    theme::solid_text(accent(theme))
                } else {
                    theme::solid_text(text_muted(theme))
                }
            }),
    )
    .padding([6, 12])
    .style(move |theme: &Theme, status| {
        let dark = is_dark(theme);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let background = if is_active {
            surface(theme)
        } else if hovered {
            accent_soft(theme)
        } else {
            iced::Color::TRANSPARENT
        };
        button::Style {
            snap: false,
            background: Some(iced::Background::Color(background)),
            text_color: if is_active {
                accent(theme)
            } else {
                text_muted(theme)
            },
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(9),
            },
            shadow: if is_active && !dark {
                iced::Shadow {
                    color: colors::rgba(0x2B, 0x1F, 0x6B, 0.12),
                    offset: iced::Vector::new(0.0, 1.0),
                    blur_radius: 3.0,
                }
            } else {
                iced::Shadow::default()
            },
        }
    })
    .on_press_maybe((!is_active).then_some(message))
    .into()
}

fn localized(language: AppLanguage, chinese: &'static str, english: &'static str) -> &'static str {
    match language {
        AppLanguage::Chinese => chinese,
        AppLanguage::English => english,
    }
}

#[allow(dead_code)]
fn _keep() {
    let _ = text_strong as fn(&Theme) -> iced::Color;
}
