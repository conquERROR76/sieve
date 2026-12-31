use std::collections::{HashSet, VecDeque};
use std::net::IpAddr;
use std::sync::RwLock;

use crate::config::{normalize_domain, normalize_host_for_match, ExclusionShieldConfig, SieveConfig};

/// Domains whose traffic uses UDP (e.g., Discord Voice, STUN/TURN) and MUST NEVER be redirected to 127.0.0.1 DNS.
pub const UDP_PASSTHROUGH_DOMAINS: &[&str] = &["discord.media"];

/// Captive portal & connectivity check domains (GSBWIFI / KYK / Windows NCSI / Apple) that MUST bypass DPI & DoH.
pub const CAPTIVE_PORTAL_DOMAINS: &[&str] = &[
    "wifi.gsb.gov.tr",
    "captive.gsb.gov.tr",
    "giris.gsb.gov.tr",
    "gsb.gov.tr",
    "kyk.gov.tr",
    "eduroam.org",
    "eduroam.org.tr",
    "ulakbim.gov.tr",
    "msftconnecttest.com",
    "msftncsi.com",
    "captive.apple.com",
    "connectivitycheck.gstatic.com",
    "connectivitycheck.android.com",
    "clients3.google.com",
    "detectportal.firefox.com",
    "nmcheck.gnome.org",
    "neverssl.com",
];

pub fn is_captive_portal_domain(hostname: &str) -> bool {
    let Some(h) = normalize_host_for_match(hostname) else {
        return false;
    };
    CAPTIVE_PORTAL_DOMAINS
        .iter()
        .any(|rule| matches_domain_or_subdomain(&h, rule))
}

pub fn is_udp_passthrough(hostname: &str) -> bool {
    let Some(h) = normalize_host_for_match(hostname) else {
        return false;
    };
    if h.starts_with("stun.") || h.starts_with("turn.") || h.starts_with("stun-") || h.starts_with("turn-") {
        return true;
    }
    UDP_PASSTHROUGH_DOMAINS
        .iter()
        .any(|rule| matches_domain_or_subdomain(&h, rule))
}

pub const ANTICHEAT_GAME_DOMAINS: &[&str] = &[
    // Riot Vanguard & Riot Games (LoL, Valorant)
    "riotgames.com",
    "riotcdn.net",
    "pvp.net",
    "valorant.com",
    "playvalorant.com",
    "leagueoflegends.com",
    // Easy Anti-Cheat (EAC) & Epic Online Services
    "easy.ac",
    "easyanticheat.net",
    "epicgames.com",
    "unrealengine.com",
    // FACEIT Anti-Cheat
    "faceit.com",
    // BattlEye
    "battleye.com",
    // Valve VAC / Steam
    "steampowered.com",
    "steamcommunity.com",
    "steamstatic.com",
    "steamcontent.com",
    "valvesoftware.com",
    // Activision Ricochet & Battle.net / Blizzard
    "activision.com",
    "callofduty.com",
    "battle.net",
    "blizzard.com",
    // EA Javelin (EA AntiCheat) & EA/Origin
    "ea.com",
    "origin.com",
    // Other major gaming platforms
    "ubisoft.com",
    "ubi.com",
    "xboxlive.com",
    "playstation.net",
];

pub fn is_anticheat_domain(hostname: &str) -> bool {
    let Some(h) = normalize_host_for_match(hostname) else {
        return false;
    };
    ANTICHEAT_GAME_DOMAINS
        .iter()
        .any(|rule| matches_domain_or_subdomain(&h, rule))
}

pub const BANK_GOV_DOMAINS: &[&str] = &[
    "gov.tr",
    "bel.tr",
    "edu.tr",
    "pol.tr",
    "tsk.tr",
    "turkiye.gov.tr",
    "garantibbva.com.tr",
    "garanti.com.tr",
    "isbank.com.tr",
    "yapikredi.com.tr",
    "akbank.com",
    "ziraatbank.com.tr",
    "vakifbank.com.tr",
    "halkbank.com.tr",
    "qnbfinansbank.com",
    "qnb.com.tr",
    "denizbank.com",
    "teb.com.tr",
    "ing.com.tr",
    "kuveytturk.com.tr",
    "enpara.com",
    "papara.com",
    "iyzico.com",
    "bkm.com.tr",
    "troyodeme.com",
    "paycell.com.tr",
    "nkolay.com.tr",
    "getirfinans.com",
    "getirfinans.com.tr",
];

const SESSION_AUTO_CAP: usize = 4096;

struct SessionAutoCache {
    order: VecDeque<String>,
    set: HashSet<String>,
}

impl SessionAutoCache {
    fn new() -> Self {
        Self {
            order: VecDeque::new(),
            set: HashSet::new(),
        }
    }

    fn insert(&mut self, domain: String) {
        if self.set.contains(&domain) {
            return;
        }
        while self.order.len() >= SESSION_AUTO_CAP {
            if let Some(old) = self.order.pop_front() {
                self.set.remove(&old);
            }
        }
        self.set.insert(domain.clone());
        self.order.push_back(domain);
    }

    fn clear(&mut self) {
        self.order.clear();
        self.set.clear();
    }

    fn len(&self) -> usize {
        self.set.len()
    }

    fn matches(&self, host: &str) -> bool {
        if self.set.contains(host) {
            return true;
        }
        let mut cur = host;
        while let Some(dot) = cur.find('.') {
            cur = &cur[dot + 1..];
            if !cur.contains('.') {
                break;
            }
            if self.set.contains(cur) {
                return true;
            }
        }
        false
    }
}

pub struct DomainMatcher {
    rules: RwLock<Vec<String>>,
    session_auto: RwLock<SessionAutoCache>,
}

impl Default for DomainMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl DomainMatcher {
    pub fn new() -> Self {
        Self {
            rules: RwLock::new(Vec::new()),
            session_auto: RwLock::new(SessionAutoCache::new()),
        }
    }

    pub fn update<I, S>(&self, rules: I)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut set = HashSet::new();
        for r in rules {
            if let Some(norm) = normalize_domain(r.as_ref()) {
                set.insert(norm);
            }
        }
        let mut vec: Vec<String> = set.into_iter().collect();
        vec.sort();
        let mut guard = self.rules.write().unwrap_or_else(|e| e.into_inner());
        *guard = vec;
    }

    pub fn update_from_config(&self, cfg: &SieveConfig) {
        self.update(cfg.all_enabled_domains());
    }

    pub fn add_session_domain(&self, host: &str) {
        if let Some(norm) = normalize_host_for_match(host) {
            let mut guard = self.session_auto.write().unwrap_or_else(|e| e.into_inner());
            guard.insert(norm);
        }
    }

    pub fn clear_session_domains(&self) {
        let mut guard = self.session_auto.write().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }

    pub fn rule_count(&self) -> usize {
        self.rules.read().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn session_auto_count(&self) -> usize {
        self.session_auto.read().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn snapshot_rules(&self) -> Vec<String> {
        self.rules.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn is_matched(&self, hostname: &str) -> bool {
        let Some(h) = normalize_host_for_match(hostname) else {
            return false;
        };

        {
            let guard = self.rules.read().unwrap_or_else(|e| e.into_inner());
            if matches_list(&h, &guard) {
                return true;
            }
        }

        let session = self.session_auto.read().unwrap_or_else(|e| e.into_inner());
        session.matches(&h)
    }
}

pub struct ExclusionShield {
    rules: RwLock<Vec<String>>,
    protect_anticheat: RwLock<bool>,
    protect_banks_gov: RwLock<bool>,
}

impl Default for ExclusionShield {
    fn default() -> Self {
        let shield = Self {
            rules: RwLock::new(Vec::new()),
            protect_anticheat: RwLock::new(true),
            protect_banks_gov: RwLock::new(true),
        };
        shield.update_from_config(&ExclusionShieldConfig::default());
        shield
    }
}

impl ExclusionShield {
    pub fn update_from_config(&self, cfg: &ExclusionShieldConfig) {
        let mut set = HashSet::new();
        if cfg.protect_anticheat_games {
            for d in ANTICHEAT_GAME_DOMAINS {
                set.insert((*d).to_string());
            }
        }
        if cfg.protect_banks_gov {
            for d in BANK_GOV_DOMAINS {
                set.insert((*d).to_string());
            }
        }
        // Captive portal & OS connectivity probes are ALWAYS excluded (GSBWIFI login safety)
        for d in CAPTIVE_PORTAL_DOMAINS {
            set.insert((*d).to_string());
        }
        for d in &cfg.custom_exclusions {
            if let Some(norm) = normalize_domain(d) {
                set.insert(norm);
            }
        }
        let mut list: Vec<String> = set.into_iter().collect();
        list.sort();

        *self.protect_anticheat.write().unwrap_or_else(|e| e.into_inner()) = cfg.protect_anticheat_games;
        *self.protect_banks_gov.write().unwrap_or_else(|e| e.into_inner()) = cfg.protect_banks_gov;
        *self.rules.write().unwrap_or_else(|e| e.into_inner()) = list;
    }

    pub fn is_excluded(&self, hostname: &str) -> bool {
        let Some(h) = normalize_host_for_match(hostname) else {
            return true;
        };

        if !h.contains('.')
            || h == "localhost"
            || h.ends_with(".localhost")
            || h.ends_with(".local")
            || h.ends_with(".lan")
            || h.ends_with(".internal")
            || h.ends_with(".home.arpa")
            || h.parse::<IpAddr>().is_ok()
        {
            return true;
        }

        let guard = self.rules.read().unwrap_or_else(|e| e.into_inner());
        matches_list(&h, &guard)
    }

    pub fn snapshot(&self) -> Vec<String> {
        self.rules.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

pub fn matches_domain_or_subdomain(host: &str, rule: &str) -> bool {
    if host.eq_ignore_ascii_case(rule) {
        return true;
    }
    if host.len() > rule.len() {
        let diff = host.len() - rule.len();
        if host.as_bytes()[diff - 1] == b'.' && host[diff..].eq_ignore_ascii_case(rule) {
            return true;
        }
    }
    false
}

fn matches_list(host: &str, rules: &[String]) -> bool {
    rules.iter().any(|rule| matches_domain_or_subdomain(host, rule))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_matching_works_without_partial_suffix_bugs() {
        let m = DomainMatcher::new();
        m.update(["gofile.io", "mediafire.com", "discord.com"]);

        assert!(m.is_matched("gofile.io"));
        assert!(m.is_matched("store99.gofile.io"));
        assert!(m.is_matched("download1234.mediafire.com"));
        assert!(m.is_matched("API.DISCORD.COM."));

        assert!(!m.is_matched("evilgofile.io"));
        assert!(!m.is_matched("example.com"));
    }

    #[test]
    fn udp_passthrough_protects_discord_voice_and_stun() {
        assert!(is_udp_passthrough("discord.media"));
        assert!(is_udp_passthrough("bucharest1234.discord.media"));
        assert!(is_udp_passthrough("stun.l.google.com"));
        assert!(is_udp_passthrough("turn.example.com"));
        assert!(!is_udp_passthrough("discord.com"));
        assert!(!is_udp_passthrough("gateway.discord.gg"));
    }

    #[test]
    fn session_auto_supports_subdomains_and_evicts_cleanly() {
        let m = DomainMatcher::new();
        m.add_session_domain("example-blocked.org");
        assert!(m.is_matched("cdn.example-blocked.org"));
        assert!(m.is_matched("example-blocked.org"));

        for i in 0..(SESSION_AUTO_CAP + 10) {
            m.add_session_domain(&format!("s{}.test.net", i));
        }
        assert_eq!(m.session_auto_count(), SESSION_AUTO_CAP);
    }

    #[test]
    fn exclusion_shield_blocks_banks_gov_and_anticheat() {
        let shield = ExclusionShield::default();
        assert!(shield.is_excluded("www.turkiye.gov.tr"));
        assert!(shield.is_excluded("api.garantibbva.com.tr"));
        assert!(shield.is_excluded("auth.riotgames.com"));
        assert!(shield.is_excluded("store.steampowered.com"));
        assert!(shield.is_excluded("localhost"));
        assert!(shield.is_excluded("printer.local"));
        assert!(shield.is_excluded("192.168.1.1"));

        assert!(!shield.is_excluded("discord.com"));
        assert!(!shield.is_excluded("api.gofile.io"));
        assert!(shield.is_excluded("sub.localhost"));
        assert!(shield.is_excluded("a.b.localhost"));
    }
}
