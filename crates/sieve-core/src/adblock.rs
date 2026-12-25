use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::RwLock;

/// Built-in, zero-false-positive ad, tracker, telemetry and mobile/Smart-TV ad domain list.
/// Matches exact domains and all subdomains (e.g. `doubleclick.net` blocks `ad.doubleclick.net`).
const AD_BLOCK_DOMAINS: &[&str] = &[
    // Google Ads & DoubleClick
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "googletagservices.com",
    "googletagmanager.com",
    "pagead2.googlesyndication.com",
    "adservice.google.com",
    "adservice.google.com.tr",
    "ads.youtube.com",
    "ade.googlesyndication.com",
    "fundingchoicesmessages.google.com",
    // Major Ad Networks
    "adnxs.com",
    "adsrvr.org",
    "adform.net",
    "advertising.com",
    "adroll.com",
    "adcolony.com",
    "admob.com",
    "amazon-adsystem.com",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "indexww.com",
    "smartadserver.com",
    "bidswitch.net",
    "sharethrough.com",
    "33across.com",
    "triplelift.com",
    "media.net",
    "mgid.com",
    "revcontent.com",
    "zedo.com",
    "popads.net",
    "popcash.net",
    "propellerads.com",
    "exoclick.com",
    "juicyads.com",
    "trafficjunky.net",
    "clickadu.com",
    "adsterra.com",
    "hilltopads.net",
    // Mobile Game & App Ad SDKs (Hotspot phones/tablets)
    "applovin.com",
    "applvn.com",
    "unityads.unity3d.com",
    "vungle.com",
    "ironsrc.com",
    "supersonicads.com",
    "chartboost.com",
    "inmobi.com",
    "mopub.com",
    "fyber.com",
    "tapjoy.com",
    "startappservice.com",
    "pangle-global.com",
    "pangleglobal.com",
    "liftoff.io",
    "mintegral.com",
    "rayjump.com",
    "adjust.com",
    "appsflyer.com",
    "branch.io",
    // Analytics & Trackers
    "scorecardresearch.com",
    "quantserve.com",
    "hotjar.com",
    "mixpanel.com",
    "segment.io",
    "mouseflow.com",
    "crazyegg.com",
    "fullstory.com",
    "omtrdc.net",
    "demdex.net",
    "krxd.net",
    "bluekai.com",
    "exelator.com",
    "rlcdn.com",
    "tapad.com",
    "agkn.com",
    "adsymptotic.com",
    "adobedtm.com",
    // Social / Regional Ad Hosts
    "an.facebook.com",
    "ads.tiktok.com",
    "analytics.tiktok.com",
    "ads-api.twitter.com",
    "ads.twitter.com",
    "ads.reddit.com",
    "events.redditmedia.com",
    "ads.linkedin.com",
    "ads.pinterest.com",
    "ads.snapchat.com",
    "an.yandex.ru",
    "mc.yandex.ru",
    "adfox.ru",
    "gemius.pl",
    "reklamstore.com",
    "admost.com",
    // Smart TV & OS Ads
    "samsungads.com",
    "ad.lgappstv.com",
    "lge.com.edgesuite.net",
    "ads.roku.com",
    "logs.roku.com",
    "advertising.apple.com",
    "iadsdk.apple.com",
    "ads.msn.com",
    "adnxs.com",
];

pub struct AdBlocker {
    enabled: AtomicBool,
    blocked_count: AtomicU64,
    rules: HashSet<&'static str>,
    custom_whitelist: RwLock<Vec<String>>,
    custom_blocklist: RwLock<Vec<String>>,
}

impl Default for AdBlocker {
    fn default() -> Self {
        Self::new(false)
    }
}

impl AdBlocker {
    pub fn new(enabled: bool) -> Self {
        let rules: HashSet<&'static str> = AD_BLOCK_DOMAINS.iter().copied().collect();
        Self {
            enabled: AtomicBool::new(enabled),
            blocked_count: AtomicU64::new(0),
            rules,
            custom_whitelist: RwLock::new(Vec::new()),
            custom_blocklist: RwLock::new(Vec::new()),
        }
    }

    pub fn set_custom_rules(&self, whitelist: Vec<String>, blocklist: Vec<String>) {
        let clean = |list: Vec<String>| -> Vec<String> {
            list.into_iter()
                .map(|s| s.trim().trim_end_matches('.').to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        };
        *self.custom_whitelist.write().unwrap_or_else(|e| e.into_inner()) = clean(whitelist);
        *self.custom_blocklist.write().unwrap_or_else(|e| e.into_inner()) = clean(blocklist);
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn blocked_count(&self) -> u64 {
        self.blocked_count.load(Ordering::Relaxed)
    }

    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }

    /// Returns true if ad-blocking is enabled and `host` matches a known ad/tracker domain
    /// (exact match or subdomain). Increments `blocked_count` on hit.
    pub fn check_and_count(&self, host: &str) -> bool {
        if !self.is_enabled() {
            return false;
        }
        if self.matches_domain(host) {
            self.blocked_count.fetch_add(1, Ordering::Relaxed);
            return true;
        }
        false
    }

    pub fn matches_domain(&self, host: &str) -> bool {
        let clean = host.trim().trim_end_matches('.').to_ascii_lowercase();
        if clean.is_empty() {
            return false;
        }
        // Never block captive portal probes, Eduroam/GSBWiFi auth, gov/edu domains, or OCSP/CRL checks
        if crate::matcher::is_captive_portal_domain(&clean)
            || crate::matcher::matches_domain_or_subdomain(&clean, "gov.tr")
            || crate::matcher::matches_domain_or_subdomain(&clean, "edu.tr")
            || clean.starts_with("ocsp.")
            || clean.starts_with("ocsp2.")
            || clean.starts_with("crl.")
        {
            return false;
        }
        {
            let wl = self.custom_whitelist.read().unwrap_or_else(|e| e.into_inner());
            if wl
                .iter()
                .any(|rule| crate::matcher::matches_domain_or_subdomain(&clean, rule))
            {
                return false;
            }
        }
        {
            let bl = self.custom_blocklist.read().unwrap_or_else(|e| e.into_inner());
            if bl
                .iter()
                .any(|rule| crate::matcher::matches_domain_or_subdomain(&clean, rule))
            {
                return true;
            }
        }
        if self.rules.contains(clean.as_str()) {
            return true;
        }
        // Walk parent suffixes: `a.b.doubleclick.net` -> `b.doubleclick.net` -> `doubleclick.net`
        let mut s = clean.as_str();
        while let Some(idx) = s.find('.') {
            s = &s[idx + 1..];
            if self.rules.contains(s) {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adblocker_matches_exact_and_subdomains_without_false_positives() {
        let ab = AdBlocker::new(true);
        assert!(ab.check_and_count("doubleclick.net"));
        assert!(ab.check_and_count("googleads.g.doubleclick.net."));
        assert!(ab.check_and_count("ads.tiktok.com"));
        assert!(ab.check_and_count("sdk.applovin.com"));
        assert!(!ab.check_and_count("discord.com"));
        assert!(!ab.check_and_count("youtube.com"));
        assert!(!ab.check_and_count("google.com"));
        assert!(!ab.check_and_count("notdoubleclick.net"));
        assert_eq!(ab.blocked_count(), 4);

        ab.set_enabled(false);
        assert!(!ab.check_and_count("doubleclick.net"));
    }

    #[test]
    fn adblocker_custom_whitelist_and_blocklist_work() {
        let ab = AdBlocker::new(true);
        ab.set_custom_rules(
            vec!["doubleclick.net".into(), "tracker.custom.test".into()],
            vec!["custom.test".into()],
        );
        // Whitelist overrides both built-in and custom block rules
        assert!(!ab.check_and_count("ad.doubleclick.net"));
        assert!(!ab.check_and_count("tracker.custom.test"));
        // Custom blocklist matches exact and subdomains
        assert!(ab.check_and_count("custom.test"));
        assert!(ab.check_and_count("sub.custom.test."));
        assert_eq!(ab.blocked_count(), 2);
    }

    #[test]
    fn adblocker_never_blocks_captive_portal_eduroam_or_gov_domains() {
        let ab = AdBlocker::new(true);
        ab.set_custom_rules(
            vec![],
            vec![
                "wifi.gsb.gov.tr".into(),
                "eduroam.org.tr".into(),
                "obs.itu.edu.tr".into(),
                "connectivitycheck.android.com".into(),
                "ocsp.digicert.com".into(),
                "crl.globalsign.com".into(),
                "turkiye.gov.tr".into(),
            ],
        );
        assert!(!ab.check_and_count("wifi.gsb.gov.tr"));
        assert!(!ab.check_and_count("giris.gsb.gov.tr"));
        assert!(!ab.check_and_count("eduroam.org"));
        assert!(!ab.check_and_count("eduroam.org.tr"));
        assert!(!ab.check_and_count("ulakbim.gov.tr"));
        assert!(!ab.check_and_count("obs.itu.edu.tr"));
        assert!(!ab.check_and_count("connectivitycheck.gstatic.com"));
        assert!(!ab.check_and_count("connectivitycheck.android.com"));
        assert!(!ab.check_and_count("ocsp.digicert.com"));
        assert!(!ab.check_and_count("crl.globalsign.com"));
        assert!(!ab.check_and_count("turkiye.gov.tr"));
        // Normal ads still blocked
        assert!(ab.check_and_count("ads.tiktok.com"));
    }
}
