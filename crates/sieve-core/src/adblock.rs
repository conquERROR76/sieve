use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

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
        }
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
}
