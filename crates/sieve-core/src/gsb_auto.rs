//! Read-only route and WLAN checks for the opt-in GSBWiFi profile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Network {
    Gsb(u32),
    Other,
    Unknown,
}

fn identify(index: u32, ssid: &[u8]) -> Network {
    if ssid == b"GSBWIFI" {
        Network::Gsb(index)
    } else {
        Network::Other
    }
}

fn same_default_route(routes: [Option<(u32, u8)>; 3]) -> Option<u32> {
    let (first, prefix) = routes[0]?;
    if prefix != 0 || routes[1] != Some((first, 0)) {
        return None;
    }
    if routes[2].is_some_and(|route| route != (first, 0)) {
        return None;
    }
    Some(first)
}

#[derive(Default)]
pub(crate) struct AttemptBudget {
    connection: Option<(u32, u64)>,
    attempts: usize,
}

impl AttemptBudget {
    pub fn take(&mut self, index: u32, generation: u64) -> bool {
        if self.connection != Some((index, generation)) {
            self.connection = Some((index, generation));
            self.attempts = 0;
        }
        if self.attempts >= 30 {
            return false;
        }
        self.attempts += 1;
        true
    }
}

#[cfg(windows)]
pub(crate) fn current_network() -> Network {
    use socket2::SockAddr;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
    use windows::Win32::Foundation::{ERROR_NETWORK_UNREACHABLE, ERROR_NOT_FOUND, HANDLE};
    use windows::Win32::NetworkManagement::IpHelper::*;
    use windows::Win32::NetworkManagement::WiFi::*;

    fn route(ip: IpAddr) -> Result<Option<MIB_IPFORWARD_ROW2>, ()> {
        let dest = SockAddr::from(SocketAddr::new(ip, 0));
        let mut row = MIB_IPFORWARD_ROW2::default();
        let mut source = Default::default();
        let error = unsafe {
            GetBestRoute2(
                None,
                0,
                None,
                dest.as_ptr().cast(),
                0,
                &mut row,
                &mut source,
            )
        };
        if error.is_ok() {
            Ok(Some(row))
        } else if error == ERROR_NOT_FOUND || error == ERROR_NETWORK_UNREACHABLE {
            Ok(None)
        } else {
            Err(())
        }
    }

    // Sample both IPv4 halves (including VPN /1 routes) and both IP families.
    // A competing route, a more specific route, or an API error prevents activation.
    let targets = [
        IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
        IpAddr::V4(Ipv4Addr::new(208, 67, 222, 222)),
        IpAddr::V6(Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111)),
    ];
    let mut routes = [None; 3];
    for (n, ip) in targets.into_iter().enumerate() {
        let Ok(row) = route(ip) else {
            return Network::Unknown;
        };
        routes[n] = row.map(|r| (r.InterfaceIndex, r.DestinationPrefix.PrefixLength));
    }
    let Some(index) = same_default_route(routes) else {
        return Network::Other;
    };
    unsafe {
        let mut iface = MIB_IF_ROW2 {
            InterfaceIndex: index,
            ..Default::default()
        };
        if GetIfEntry2(&mut iface).is_err() {
            return Network::Unknown;
        }
        if iface.Type != IF_TYPE_IEEE80211 {
            return Network::Other;
        }
        let mut client = HANDLE::default();
        let mut version = 0;
        if WlanOpenHandle(2, None, &mut version, &mut client) != 0 {
            return Network::Unknown;
        }
        let mut size = 0;
        let mut data = std::ptr::null_mut();
        let err = WlanQueryInterface(
            client,
            &iface.InterfaceGuid,
            wlan_intf_opcode_current_connection,
            None,
            &mut size,
            &mut data,
            None,
        );
        let network = if err == 0 && !data.is_null() {
            let network = if size as usize >= std::mem::size_of::<WLAN_CONNECTION_ATTRIBUTES>() {
                let attrs = &*data.cast::<WLAN_CONNECTION_ATTRIBUTES>();
                let ssid = &attrs.wlanAssociationAttributes.dot11Ssid;
                if attrs.isState == wlan_interface_state_connected {
                    ssid.ucSSID
                        .get(..ssid.uSSIDLength as usize)
                        .map(|name| identify(index, name))
                        .unwrap_or(Network::Unknown)
                } else {
                    Network::Other
                }
            } else {
                Network::Unknown
            };
            WlanFreeMemory(data);
            network
        } else {
            Network::Unknown
        };
        WlanCloseHandle(client, None);
        network
    }
}

#[cfg(not(windows))]
pub(crate) fn current_network() -> Network {
    Network::Unknown
}

#[cfg(windows)]
pub fn current_wifi_ssid() -> Option<String> {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::NetworkManagement::WiFi::*;
    unsafe {
        let mut client = HANDLE::default();
        let mut version = 0;
        if WlanOpenHandle(2, None, &mut version, &mut client) != 0 {
            return None;
        }
        let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        let mut found: Option<String> = None;
        if WlanEnumInterfaces(client, None, &mut list_ptr) == 0 && !list_ptr.is_null() {
            let count = (*list_ptr).dwNumberOfItems as usize;
            let items_ptr = std::ptr::addr_of!((*list_ptr).InterfaceInfo) as *const WLAN_INTERFACE_INFO;
            for i in 0..count {
                let info = &*items_ptr.add(i);
                let mut size = 0u32;
                let mut data = std::ptr::null_mut();
                if WlanQueryInterface(
                    client,
                    &info.InterfaceGuid,
                    wlan_intf_opcode_current_connection,
                    None,
                    &mut size,
                    &mut data,
                    None,
                ) == 0
                    && !data.is_null()
                {
                    if size as usize >= std::mem::size_of::<WLAN_CONNECTION_ATTRIBUTES>() {
                        let attrs = &*data.cast::<WLAN_CONNECTION_ATTRIBUTES>();
                        if attrs.isState == wlan_interface_state_connected {
                            let ssid = &attrs.wlanAssociationAttributes.dot11Ssid;
                            if let Some(bytes) = ssid.ucSSID.get(..ssid.uSSIDLength as usize) {
                                let s = String::from_utf8_lossy(bytes).trim().to_string();
                                if !s.is_empty() {
                                    found = Some(s);
                                }
                            }
                        }
                    }
                    WlanFreeMemory(data);
                    if found.is_some() {
                        break;
                    }
                }
            }
            WlanFreeMemory(list_ptr.cast());
        }
        WlanCloseHandle(client, None);
        found
    }
}

#[cfg(not(windows))]
pub fn current_wifi_ssid() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_only_exact_ssid_bytes() {
        assert_eq!(identify(12, b"GSBWIFI"), Network::Gsb(12));
        for name in [
            b"GSBWIFI_guest".as_slice(),
            b"GSBWIFI ",
            b"gsbwifi",
            b"GSBWIFI\0",
            b"",
        ] {
            assert_eq!(identify(12, name), Network::Other);
        }
    }

    #[test]
    fn retries_are_bounded_per_connection_and_explicit_request() {
        let mut budget = AttemptBudget::default();
        for _ in 0..30 {
            assert!(budget.take(4, 0));
        }
        assert!(!budget.take(4, 0));
        assert!(budget.take(4, 1));
        for _ in 1..30 {
            assert!(budget.take(4, 1));
        }
        assert!(budget.take(5, 1));
    }

    #[test]
    fn requires_one_default_route_across_both_address_families() {
        let wifi = Some((7, 0));
        let ethernet = Some((8, 0));
        let vpn_half = Some((7, 1));
        assert_eq!(same_default_route([wifi, wifi, None]), Some(7));
        assert_eq!(same_default_route([wifi, wifi, wifi]), Some(7));
        assert_eq!(same_default_route([None, None, None]), None);
        assert_eq!(same_default_route([wifi, wifi, ethernet]), None);
        assert_eq!(same_default_route([vpn_half, wifi, None]), None);
        assert_eq!(same_default_route([wifi, ethernet, None]), None);
    }
}
