use ssh_core::credential::{self, Credential};
use ssh_core::network::{self, NetworkInterface};
use ssh_core::scanner::Device;
use ssh_core::ssh::auth::VerifyCredentialPair;

use super::{ShellApp, VerifyCredentialInput};

const MAX_VERIFY_USERNAMES: usize = 4;
const MAX_VERIFY_PASSWORDS: usize = 4;
const MAX_VERIFY_PAIRS: usize = 8;

pub(super) fn split_credential_tokens(text: &str) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    for part in text.split([',', '，', ';', '；', '\n']) {
        let token = part.trim();
        if !token.is_empty() && !tokens.iter().any(|existing| existing == token) {
            tokens.push(token.to_owned());
        }
    }
    tokens
}

impl ShellApp {
    pub(super) fn selected_network(&self) -> Option<&NetworkInterface> {
        network::select_by_id(&self.networks, self.selected_network_id.as_deref())
    }

    pub(super) fn selected_device(&self) -> Option<&Device> {
        self.selected_device_id
            .as_deref()
            .and_then(|selected_id| self.devices.iter().find(|device| device.id == selected_id))
    }

    pub(super) fn selected_credential(&self) -> Option<&Credential> {
        self.selected_username
            .as_deref()
            .and_then(|username| credential::find_by_username(&self.credentials, username))
    }

    pub(super) fn normalized_ssh_username(&self) -> Option<String> {
        let username = self.ssh_username.trim();
        (!username.is_empty()).then(|| username.to_owned())
    }

    pub(super) fn normalized_ssh_password(&self) -> Option<String> {
        let password = self.password.trim();
        (!password.is_empty()).then(|| password.to_owned())
    }

    pub(super) fn current_verify_input_signature(&self) -> (Option<String>, Option<String>) {
        (
            self.normalized_ssh_username(),
            self.normalized_ssh_password(),
        )
    }

    pub(super) fn verify_credential_input(&self) -> VerifyCredentialInput {
        match (
            self.normalized_ssh_username(),
            self.normalized_ssh_password(),
        ) {
            (Some(username), Some(password)) => {
                VerifyCredentialInput::UsernamePassword { username, password }
            }
            (Some(username), None) => VerifyCredentialInput::UsernameOnly { username },
            (None, Some(_)) => VerifyCredentialInput::PasswordOnly,
            (None, None) => VerifyCredentialInput::Empty,
        }
    }

    pub(super) fn resolve_verify_credentials(&self) -> Option<(String, Option<String>)> {
        match self.verify_credential_input() {
            VerifyCredentialInput::UsernameOnly { username } => Some((username, None)),
            VerifyCredentialInput::UsernamePassword { username, password } => {
                Some((username, Some(password)))
            }
            VerifyCredentialInput::PasswordOnly | VerifyCredentialInput::Empty => None,
        }
    }

    /// Builds the credential pairs used for batch verification. Multiple
    /// usernames and comma-separated passwords are supported; the cross
    /// product is capped so a typo cannot fan out into too many SSH attempts.
    pub(super) fn resolve_verify_credential_pairs(&self) -> Option<Vec<VerifyCredentialPair>> {
        let usernames = split_credential_tokens(&self.ssh_username);
        if usernames.is_empty() {
            return None;
        }
        let passwords = split_credential_tokens(&self.password);
        let mut pairs = Vec::new();

        if passwords.is_empty() {
            for username in usernames.into_iter().take(MAX_VERIFY_USERNAMES) {
                pairs.push(VerifyCredentialPair {
                    username,
                    password: None,
                });
            }
        } else {
            'outer: for username in usernames.into_iter().take(MAX_VERIFY_USERNAMES) {
                for password in passwords.iter().take(MAX_VERIFY_PASSWORDS) {
                    pairs.push(VerifyCredentialPair {
                        username: username.clone(),
                        password: Some(password.clone()),
                    });
                    if pairs.len() >= MAX_VERIFY_PAIRS {
                        break 'outer;
                    }
                }
            }
        }

        Some(pairs)
    }

    /// Credential used for launching external tools: prefers the credential
    /// that actually passed verification for this host, otherwise falls back
    /// to the first token of the input fields.
    pub(super) fn launch_credential_for(
        &self,
        device_ip: &str,
    ) -> Option<(String, Option<String>)> {
        if let Some(verified) = self.verified_credentials_by_ip.get(device_ip) {
            return Some((verified.username.clone(), verified.password.clone()));
        }
        let username = split_credential_tokens(&self.ssh_username)
            .into_iter()
            .next()?;
        let password = split_credential_tokens(&self.password).into_iter().next();
        Some((username, password))
    }

    pub(super) fn sync_selected_username_from_input(&mut self) {
        self.selected_username = self
            .normalized_ssh_username()
            .filter(|username| credential::find_by_username(&self.credentials, username).is_some());
    }

    pub(super) fn has_verify_inputs(&self) -> bool {
        self.resolve_verify_credentials().is_some()
    }

    pub(super) fn normalized_rustdesk_password(&self) -> Option<String> {
        if !self.vnc_enabled {
            return None;
        }

        let password = self.vnc_password.trim();
        (!password.is_empty()).then_some(password.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::split_credential_tokens;

    #[test]
    fn splits_and_dedupes_credential_tokens() {
        assert_eq!(
            split_credential_tokens("root, admin，root; pi\n"),
            vec!["root", "admin", "pi"]
        );
        assert!(split_credential_tokens("  ,; ").is_empty());
    }
}
