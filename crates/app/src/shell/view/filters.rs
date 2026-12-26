use iced::widget::{Space, button, container, row, text};
use iced::{Alignment, Element, Length, Theme, border};
use ui::theme::{self, AppLanguage, colors, fonts};

use crate::message::Message;

use super::super::{ScanResultFilter, ShellApp};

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
    .padding(2)
    .style(|theme: &Theme| {
        let dark = is_dark(theme);
        container::Style::default()
            .background(if dark {
                colors::rgb(0x18, 0x21, 0x33)
            } else {
                colors::rgb(0xEC, 0xEF, 0xF3)
            })
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(10),
            })
    })
    .into()
}

fn filter_button<'a>(label: &'static str, is_active: bool, message: Message) -> Element<'a, Message> {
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
                    theme::text_primary(theme)
                } else {
                    theme::text_muted(theme)
                }
            }),
    )
    .padding([5, 11])
    .style(move |theme: &Theme, status| {
        let dark = is_dark(theme);
        let palette = colors::palette(theme);
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let background = if is_active {
            if dark {
                colors::rgb(0x2A, 0x36, 0x4D)
            } else {
                colors::rgb(0xFF, 0xFF, 0xFF)
            }
        } else if hovered {
            if dark {
                colors::rgba(0xFF, 0xFF, 0xFF, 0.06)
            } else {
                colors::rgba(0x0F, 0x17, 0x2A, 0.04)
            }
        } else {
            iced::Color::TRANSPARENT
        };
        button::Style {
            snap: false,
            background: Some(iced::Background::Color(background)),
            text_color: if is_active {
                palette.text
            } else {
                palette.muted_text
            },
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(8),
            },
            shadow: if is_active && !dark {
                iced::Shadow {
                    color: colors::rgba(0x0F, 0x17, 0x2A, 0.10),
                    offset: iced::Vector::new(0.0, 1.0),
                    blur_radius: 2.0,
                }
            } else {
                iced::Shadow::default()
            },
        }
    })
    .on_press_maybe((!is_active).then_some(message))
    .into()
}

fn is_dark(theme: &Theme) -> bool {
    colors::palette(theme).card == colors::DARK.card
}

fn localized(language: AppLanguage, chinese: &'static str, english: &'static str) -> &'static str {
    match language {
        AppLanguage::Chinese => chinese,
        AppLanguage::English => english,
    }
}
