use iced::Task;
use ssh_core::network::{self, NetworkInterface};

use crate::message::Message;

use super::super::ShellApp;

pub(super) fn handle_refresh_networks(app: &mut ShellApp) -> Task<Message> {
    if app.visual_check.is_some()
        || app.is_refreshing_networks
        || app.is_verifying
        || app.is_connecting
    {
        return Task::none();
    }

    app.close_overlays();
    app.is_refreshing_networks = true;

    Task::perform(network::detect_interfaces(), Message::NetworksRefreshed)
}

pub(super) fn handle_networks_refreshed(
    app: &mut ShellApp,
    networks: Vec<NetworkInterface>,
) -> Task<Message> {
    app.is_refreshing_networks = false;
    apply_networks(app, networks);
    Task::none()
}

pub(super) fn handle_select_network(app: &mut ShellApp, network_id: String) -> Task<Message> {
    if !app.networks.iter().any(|network| network.id == network_id) {
        return Task::none();
    }
    app.network_dropdown_open = false;
    if app.selected_network_id.as_deref() == Some(network_id.as_str()) {
        return Task::none();
    }
    app.selected_network_id = Some(network_id);
    // Follow the newly selected adapter's subnet in the target input.
    if let Some(ip_range) = app
        .selected_network()
        .map(|network| network.ip_range.clone())
    {
        app.scan_target_input = ip_range;
    }
    // Results from the previous interface belong to another subnet.
    super::scan_impl::clear_scan_results(app);
    Task::none()
}

pub(super) fn handle_network_dropdown_opened(app: &mut ShellApp) -> Task<Message> {
    if app.network_dropdown_toggle_message().is_some() {
        app.user_dropdown_open = false;
        app.network_dropdown_open = true;
    }

    Task::none()
}

pub(super) fn handle_network_dropdown_closed(app: &mut ShellApp) -> Task<Message> {
    app.network_dropdown_open = false;
    Task::none()
}

pub(super) fn handle_select_device(app: &mut ShellApp, device_id: String) -> Task<Message> {
    if app.devices.iter().any(|device| device.id == device_id) {
        app.selected_device_id = Some(device_id);
        app.active_modal = Some(super::super::ActiveModal::DeviceDetail);
    }

    Task::none()
}

pub(super) fn handle_close_detail(app: &mut ShellApp) -> Task<Message> {
    app.selected_device_id = None;
    if matches!(
        app.active_modal,
        Some(super::super::ActiveModal::DeviceDetail)
    ) {
        app.active_modal = None;
    }
    Task::none()
}

pub(super) fn apply_networks(app: &mut ShellApp, networks: Vec<NetworkInterface>) {
    let signature = network::signature(&networks);

    if signature == app.networks_signature && networks == app.networks {
        return;
    }

    let networks = super::super::network_meta::sort_networks_for_display(networks);
    let selected = app
        .selected_network_id
        .as_deref()
        .and_then(|selected_id| networks.iter().find(|iface| iface.id == selected_id))
        .cloned()
        .or_else(|| {
            super::super::network_meta::preferred_network_id(&networks).and_then(|preferred_id| {
                networks
                    .iter()
                    .find(|iface| iface.id == preferred_id)
                    .cloned()
            })
        })
        .or_else(|| networks.first().cloned());

    let next_selected_id = selected.as_ref().map(|network| network.id.clone());
    let selection_changed = app.selected_network_id != next_selected_id;

    app.network_dropdown_open = false;
    app.networks_signature = signature;
    app.selected_network_id = next_selected_id;
    app.networks = networks;

    if (selection_changed || app.scan_target_input.trim().is_empty())
        && let Some(ip_range) = app
            .selected_network()
            .map(|network| network.ip_range.clone())
    {
        app.scan_target_input = ip_range;
    }

    if selection_changed && app.viewing_history.is_none() {
        // The interface changed under us (e.g. Wi-Fi reconnected): never show
        // hosts from the previous subnet as if they belonged to the new one.
        super::scan_impl::clear_scan_results(app);
    }
}
