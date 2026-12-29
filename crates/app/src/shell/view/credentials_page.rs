use iced::widget::{Space, button, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Fill, Length, Padding, Theme, border};
use ui::theme::{
    self, AppLanguage, colors, fonts,
    icons::{self, Glyph},
};

use crate::message::Message;

use super::super::ShellApp;
use super::style::{
    ACCENT_DEEP, accent, accent_soft, card_style, field_box_style, hairline, is_dark, muted_icon,
    surface_soft, text_muted, text_strong,
};

const RIGHT_COLUMN_WIDTH: f32 = 350.0;
const INPUT_HEIGHT: f32 = 40.0;

pub(super) fn view(app: &ShellApp) -> Element<'_, Message> {
    let lang = app.app_language;
    let busy = app.is_verifying || app.is_connecting;

    let header = column![
        text(localized(lang, "凭据管理", "Credentials"))
            .size(20)
            .font(fonts::semibold())
            .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
        text(localized(
            lang,
            "保存常用的 SSH 用户名与密码，扫描结束后会自动尝试验证。",
            "Keep SSH usernames and passwords handy so scans can verify hosts automatically.",
        ))
        .size(11)
        .font(fonts::body())
        .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
    ]
    .spacing(2);

    let left = saved_credentials_card(app, lang, busy);
    let right = column![
        credential_form_card(app, lang, busy),
        Space::new().height(Length::Fixed(14.0)),
        rustdesk_card(app, lang, busy),
    ]
    .spacing(0)
    .width(Length::Fixed(RIGHT_COLUMN_WIDTH));

    column![
        header,
        Space::new().height(Length::Fixed(14.0)),
        row![left, right]
            .spacing(14)
            .align_y(Alignment::Start)
            .width(Fill)
            .height(Fill),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn saved_credentials_card<'a>(
    app: &'a ShellApp,
    lang: AppLanguage,
    busy: bool,
) -> Element<'a, Message> {
    let count_label = match lang {
        AppLanguage::Chinese => format!("{} 个", app.credentials.len()),
        AppLanguage::English => format!("{} saved", app.credentials.len()),
    };

    let header = container(
        row![
            text(localized(lang, "已保存的凭据", "Saved credentials"))
                .size(13)
                .font(fonts::semibold())
                .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
            text(count_label)
                .size(11)
                .font(fonts::body())
                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(Padding {
        top: 14.0,
        right: 18.0,
        bottom: 12.0,
        left: 18.0,
    });

    let body: Element<'a, Message> = if app.credentials.is_empty() {
        container(
            column![
                icons::centered(Glyph::KeyRound, 44.0, 20.0, muted_icon()),
                text(localized(
                    lang,
                    "还没有保存任何凭据",
                    "No credentials saved yet"
                ))
                .size(12)
                .font(fonts::semibold())
                .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
                text(localized(
                    lang,
                    "在右侧填写用户名和密码即可添加。",
                    "Add one with the form on the right.",
                ))
                .size(11)
                .font(fonts::body())
                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .into()
    } else {
        let mut rows = column![].width(Fill);
        for (index, credential) in app.credentials.iter().enumerate() {
            if index > 0 {
                rows = rows.push(divider());
            }
            rows = rows.push(credential_row(app, lang, busy, credential));
        }
        scrollable(rows)
            .width(Fill)
            .height(Fill)
            .style(theme::styles::custom_scrollbar)
            .into()
    };

    container(column![header, divider(), body].width(Fill).height(Fill))
        .width(Fill)
        .height(Fill)
        .style(card_style)
        .clip(true)
        .into()
}

fn credential_row<'a>(
    app: &'a ShellApp,
    lang: AppLanguage,
    busy: bool,
    credential: &'a ssh_core::credential::Credential,
) -> Element<'a, Message> {
    let is_editing =
        app.editing_credential_username.as_deref() == Some(credential.username.as_str());

    let avatar = container(icons::centered(
        Glyph::KeyRound,
        34.0,
        15.0,
        if is_editing {
            ACCENT_DEEP
        } else {
            accent(&app.theme())
        },
    ))
    .width(34.0)
    .height(34.0)
    .style(move |theme: &Theme| {
        container::Style::default()
            .background(accent_soft(theme))
            .border(iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(10),
            })
    });

    let password_text = match credential
        .password
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        Some(_) => {
            let masked = "•".repeat(
                credential
                    .password
                    .as_deref()
                    .map(|p| p.chars().count().min(12))
                    .unwrap_or(0),
            );
            format!("{} {}", localized(lang, "密码", "Password"), masked)
        }
        None => localized(lang, "未保存密码", "No password saved").to_owned(),
    };

    let info = column![
        text(&credential.username)
            .size(13)
            .font(fonts::semibold())
            .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
        text(password_text)
            .size(11)
            .font(fonts::body())
            .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
    ]
    .spacing(3)
    .width(Fill);

    let edit_label = if is_editing {
        localized(lang, "取消", "Cancel")
    } else {
        localized(lang, "编辑", "Edit")
    };
    let edit_message = if is_editing {
        Message::CancelEditCredential
    } else {
        Message::StartEditCredential(credential.username.clone())
    };

    let mut actions = row![small_button(
        Glyph::Pencil,
        edit_label,
        edit_message,
        busy,
        ButtonTone::Neutral,
    ),]
    .spacing(4)
    .align_y(Alignment::Center);

    if credential.can_delete {
        actions = actions.push(small_button(
            Glyph::Trash,
            localized(lang, "删除", "Delete"),
            Message::RemoveCredential(credential.id.clone()),
            busy,
            ButtonTone::Danger,
        ));
    }

    let mut row_content = column![
        row![avatar, info, actions]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Fill),
    ]
    .spacing(10)
    .width(Fill);

    if is_editing {
        let save_message = app.save_credential_message();
        let input = container(
            text_input(
                localized(lang, "输入新密码", "New password"),
                &app.new_credential_password,
            )
            .secure(true)
            .on_input(Message::SetNewCredentialPassword)
            .size(12)
            .font(fonts::body())
            .padding([9, 0])
            .style(input_style)
            .width(Fill),
        )
        .width(Fill)
        .height(Length::Fixed(INPUT_HEIGHT))
        .padding([0, 12])
        .align_y(iced::alignment::Vertical::Center)
        .style(field_box_style);

        row_content = row_content.push(
            row![input, primary_save_button(lang, save_message)]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Fill),
        );
    }

    container(row_content)
        .width(Fill)
        .padding(Padding {
            top: 12.0,
            right: 18.0,
            bottom: 12.0,
            left: 18.0,
        })
        .into()
}

fn credential_form_card<'a>(
    app: &'a ShellApp,
    lang: AppLanguage,
    busy: bool,
) -> Element<'a, Message> {
    let editing = app.editing_credential_username.clone();
    let title: String = match (&editing, lang) {
        (Some(username), AppLanguage::Chinese) => format!("编辑凭据 · {username}"),
        (Some(username), AppLanguage::English) => format!("Edit credential · {username}"),
        (None, AppLanguage::Chinese) => String::from("添加新凭据"),
        (None, AppLanguage::English) => String::from("Add credential"),
    };
    let hint = match (&editing, lang) {
        (Some(_), AppLanguage::Chinese) => "输入新密码后保存，原密码会被覆盖。",
        (Some(_), AppLanguage::English) => "Enter a new password and save to replace the old one.",
        (None, AppLanguage::Chinese) => "用户名与密码会保存在本机配置中。",
        (None, AppLanguage::English) => "Saved locally in the app configuration.",
    };

    let username_field: Element<'a, Message> = if editing.is_some() {
        container(
            row![
                icons::centered(Glyph::KeyRound, 16.0, 12.0, muted_icon()),
                text(app.new_credential_username.clone())
                    .size(12)
                    .font(fonts::body())
                    .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .width(Fill)
        .height(Length::Fixed(INPUT_HEIGHT))
        .padding([0, 12])
        .align_y(iced::alignment::Vertical::Center)
        .style(field_box_style)
        .into()
    } else {
        field_box(
            Glyph::KeyRound,
            text_input(
                localized(lang, "用户名", "Username"),
                &app.new_credential_username,
            )
            .on_input_maybe((!busy).then_some(Message::SetNewCredentialUsername))
            .size(12)
            .font(fonts::body())
            .padding([9, 0])
            .style(input_style)
            .width(Fill),
        )
    };

    let password_field = field_box(
        Glyph::Lock,
        text_input(
            if editing.is_some() {
                localized(lang, "新密码", "New password")
            } else {
                localized(lang, "密码（可选）", "Password (optional)")
            },
            &app.new_credential_password,
        )
        .secure(true)
        .on_input_maybe((!busy).then_some(Message::SetNewCredentialPassword))
        .size(12)
        .font(fonts::body())
        .padding([9, 0])
        .style(input_style)
        .width(Fill),
    );

    let save_message = app.save_credential_message();
    let mut buttons = row![primary_save_button(lang, save_message)]
        .spacing(8)
        .align_y(Alignment::Center);
    if editing.is_some() {
        buttons = buttons.push(small_button(
            Glyph::Close,
            localized(lang, "取消", "Cancel"),
            Message::CancelEditCredential,
            false,
            ButtonTone::Neutral,
        ));
    }

    container(
        column![
            text(title)
                .size(13)
                .font(fonts::semibold())
                .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
            text(hint)
                .size(11)
                .font(fonts::body())
                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
            Space::new().height(Length::Fixed(2.0)),
            field_label(lang, localized(lang, "用户名", "Username")),
            username_field,
            field_label(lang, localized(lang, "密码", "Password")),
            password_field,
            Space::new().height(Length::Fixed(4.0)),
            buttons,
        ]
        .spacing(6)
        .width(Fill),
    )
    .width(Fill)
    .padding(18)
    .style(card_style)
    .into()
}

fn rustdesk_card<'a>(app: &'a ShellApp, lang: AppLanguage, busy: bool) -> Element<'a, Message> {
    let toggle_enabled = !busy;
    let mut content = column![
        row![
            column![
                text(localized(
                    lang,
                    "RustDesk 凭证（可选）",
                    "RustDesk credential (optional)"
                ))
                .size(13)
                .font(fonts::semibold())
                .style(move |theme: &Theme| theme::solid_text(text_strong(theme))),
                text(localized(
                    lang,
                    "通过 IP 直连时自动带上 RustDesk 密码。",
                    "Pass the RustDesk password automatically on direct IP connections.",
                ))
                .size(11)
                .font(fonts::body())
                .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
            ]
            .spacing(2)
            .width(Fill),
            ui::widgets::toggle::view(
                app.vnc_enabled,
                toggle_enabled.then_some(Message::ToggleVnc)
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Fill),
    ]
    .spacing(8)
    .width(Fill);

    if app.vnc_enabled {
        content = content.push(field_box(
            Glyph::Lock,
            text_input(
                localized(
                    lang,
                    "RustDesk 密码（可选）",
                    "RustDesk password (optional)",
                ),
                &app.vnc_password,
            )
            .secure(true)
            .on_input_maybe((!busy).then_some(Message::SetVncPassword))
            .size(12)
            .font(fonts::body())
            .padding([9, 0])
            .style(input_style)
            .width(Fill),
        ));
    }

    container(content)
        .width(Fill)
        .padding(18)
        .style(card_style)
        .into()
}

fn field_label<'a>(_lang: AppLanguage, label: &'a str) -> Element<'a, Message> {
    container(
        text(label)
            .size(10)
            .font(fonts::semibold())
            .style(move |theme: &Theme| theme::solid_text(text_muted(theme))),
    )
    .height(Length::Fixed(14.0))
    .align_y(iced::alignment::Vertical::Center)
    .into()
}

fn field_box<'a>(icon: Glyph, input: iced::widget::TextInput<'a, Message>) -> Element<'a, Message> {
    container(
        row![icons::centered(icon, 16.0, 12.0, muted_icon()), input,]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Fill),
    )
    .width(Fill)
    .height(Length::Fixed(INPUT_HEIGHT))
    .padding([0, 12])
    .align_y(iced::alignment::Vertical::Center)
    .style(field_box_style)
    .into()
}

fn input_style(theme: &Theme, _status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: iced::Background::Color(iced::Color::TRANSPARENT),
        border: iced::Border {
            color: iced::Color::TRANSPARENT,
            width: 0.0,
            radius: border::radius(0),
        },
        icon: muted_icon(),
        placeholder: colors::rgba(0x8E, 0x89, 0xAA, 0.85),
        value: if is_dark(theme) {
            colors::rgb(0xEF, 0xED, 0xF9)
        } else {
            colors::rgb(0x1B, 0x18, 0x33)
        },
        selection: colors::rgba(0x6C, 0x5C, 0xE7, 0.20),
    }
}

fn primary_save_button<'a>(lang: AppLanguage, message: Option<Message>) -> Element<'a, Message> {
    let enabled = message.is_some();
    let label = localized(lang, "保存", "Save");
    button(
        text(label)
            .size(12)
            .font(fonts::semibold())
            .style(move |_| theme::solid_text(iced::Color::WHITE)),
    )
    .padding([9, 18])
    .style(move |_theme: &Theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (start, end) = if !enabled {
            (colors::rgb(0xC7, 0xC2, 0xE2), colors::rgb(0xD3, 0xCE, 0xEA))
        } else if hovered {
            (colors::rgb(0x5A, 0x49, 0xD6), colors::rgb(0x7C, 0x63, 0xEE))
        } else {
            (colors::rgb(0x6C, 0x5C, 0xE7), colors::rgb(0x8B, 0x6F, 0xF0))
        };
        let gradient = iced::gradient::Linear::new(0.0_f32)
            .add_stop(0.0, start)
            .add_stop(1.0, end);
        button::Style {
            snap: false,
            background: Some(iced::Background::Gradient(iced::Gradient::Linear(gradient))),
            text_color: iced::Color::WHITE,
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(10),
            },
            shadow: if enabled {
                iced::Shadow {
                    color: colors::rgba(0x6C, 0x5C, 0xE7, 0.28),
                    offset: iced::Vector::new(0.0, 3.0),
                    blur_radius: 10.0,
                }
            } else {
                iced::Shadow::default()
            },
        }
    })
    .on_press_maybe(message)
    .into()
}

enum ButtonTone {
    Neutral,
    Danger,
}

fn small_button<'a>(
    glyph: Glyph,
    label: &'static str,
    message: Message,
    disabled: bool,
    tone: ButtonTone,
) -> Element<'a, Message> {
    let (fg, hover_bg) = match tone {
        ButtonTone::Neutral => (colors::rgb(0x5B, 0x58, 0x72), accent_soft_hover()),
        ButtonTone::Danger => (
            colors::rgb(0xC0, 0x2D, 0x33),
            colors::rgba(0xE5, 0x48, 0x4D, 0.10),
        ),
    };
    button(
        row![
            icons::centered(glyph, 13.0, 10.0, fg),
            text(label)
                .size(11)
                .font(fonts::body())
                .style(move |_| theme::solid_text(fg)),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding([6, 10])
    .style(move |theme: &Theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            snap: false,
            background: Some(iced::Background::Color(if hovered && !disabled {
                hover_bg
            } else if matches!(tone, ButtonTone::Neutral) {
                surface_soft(theme)
            } else {
                iced::Color::TRANSPARENT
            })),
            text_color: fg,
            border: iced::Border {
                color: iced::Color::TRANSPARENT,
                width: 0.0,
                radius: border::radius(8),
            },
            shadow: iced::Shadow::default(),
        }
    })
    .on_press_maybe((!disabled).then_some(message))
    .into()
}

fn accent_soft_hover() -> iced::Color {
    colors::rgb(0xE2, 0xDC, 0xFD)
}

fn divider<'a>() -> Element<'a, Message> {
    container(Space::new().width(Fill).height(1.0))
        .style(move |theme: &Theme| container::Style::default().background(hairline(theme)))
        .into()
}

fn localized(lang: AppLanguage, chinese: &'static str, english: &'static str) -> &'static str {
    match lang {
        AppLanguage::Chinese => chinese,
        AppLanguage::English => english,
    }
}
