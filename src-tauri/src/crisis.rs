// SPDX-License-Identifier: LicenseRef-PolyForm-Noncommercial-1.0.0
//! The emergency and support contacts behind the always-available "Get help now"
//! screen. A fixed list, never generated: the same wording and number wherever
//! it's shown.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Resource {
    pub label: String,
    pub contact: String,
    pub detail: String,
}

fn res(label: &str, contact: &str, detail: &str) -> Resource {
    Resource { label: label.into(), contact: contact.into(), detail: detail.into() }
}

fn r_trusted_person() -> Resource {
    res("Someone you trust", "", "Is there a friend you could call, or who could sit with you?")
}
fn r_sober_present() -> Resource {
    res("Get a trusted sober person present", "", "Ask a sober friend to be with you, in person if you can.")
}
fn r_emergency() -> Resource {
    res("Emergency services", "911 (US) · 112 (EU) · your local number", "If someone is in physical danger, call now — don't wait.")
}
fn r_lifeline() -> Resource {
    res("Suicide & Crisis Lifeline (US)", "988 (call or text)", "24/7 support for suicidal thoughts, self-harm, or crisis.")
}
fn r_poison() -> Resource {
    res("US Poison Control", "1-800-222-1222", "Free, confidential, 24/7 — for overdoses, bad reactions, and interactions.")
}
fn r_fireside() -> Resource {
    res("Fireside Project", "62-FIRESIDE (623-473-7433) — call or text", "Free psychedelic peer-support line (US), 11am–11pm PT.")
}
/// Not a crisis line, so it only appears on the full "Get help now" list: it's for
/// someone about to use on their own, which is a plan, not an emergency.
fn r_never_use_alone() -> Resource {
    res(
        "Never Use Alone",
        "800-484-3731 · 877-696-1996",
        "Using alone? Free, confidential, 24/7 (US). Someone stays on the line and sends help to your location if you stop responding.",
    )
}

/// The full panic-screen list, for the always-available "Get help now" screen.
/// Ordered gentlest-first — the people who could already be in the room, then
/// the phone lines — so the most reachable help is what someone reads first when
/// they're in no state to read far.
pub fn all_resources() -> Vec<Resource> {
    vec![
        r_trusted_person(),
        r_sober_present(),
        r_fireside(),
        r_never_use_alone(),
        r_emergency(),
        r_lifeline(),
        r_poison(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_resource_is_listed_once_and_has_something_to_do() {
        let all = all_resources();
        let labels: std::collections::BTreeSet<_> = all.iter().map(|r| r.label.clone()).collect();
        assert_eq!(labels.len(), all.len(), "no resource appears twice");
        assert!(all.iter().all(|r| !r.detail.is_empty()));
        assert!(all.iter().any(|r| r.contact.contains("911")));
        assert!(all.iter().any(|r| r.contact.contains("1-800-222-1222")));
    }
}
