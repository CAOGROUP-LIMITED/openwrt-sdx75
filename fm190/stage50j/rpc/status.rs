// A configured address does not establish registration, reachability or a bearer.
use serde_json::{json, Value};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
fn usable(a: IpAddr) -> bool {
    match a {
        IpAddr::V4(v) => {
            !(v.is_unspecified()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_multicast()
                || v.is_broadcast())
        }
        IpAddr::V6(v) => {
            !(v.is_unspecified()
                || v.is_loopback()
                || v.is_unicast_link_local()
                || v.is_multicast()
                || v.to_ipv4_mapped().is_some())
        }
    }
}
#[cfg(not(test))]
fn addresses() -> Option<Vec<(String, IpAddr)>> {
    let mut first = std::ptr::null_mut();
    let mut out = Vec::new();
    // SAFETY: successful getifaddrs owns a null-terminated list until freeifaddrs.
    // Read only the address family indicated by each non-null sockaddr.
    unsafe {
        if libc::getifaddrs(&mut first) != 0 {
            return None;
        }
        let mut it = first;
        while !it.is_null() {
            let a = &*it;
            it = a.ifa_next;
            if a.ifa_name.is_null() || a.ifa_addr.is_null() {
                continue;
            }
            let name = std::ffi::CStr::from_ptr(a.ifa_name).to_string_lossy();
            if !name.starts_with("rmnet_data") {
                continue;
            }
            let ip = match (*a.ifa_addr).sa_family as i32 {
                libc::AF_INET => IpAddr::V4(Ipv4Addr::from(
                    (*(a.ifa_addr as *const libc::sockaddr_in))
                        .sin_addr
                        .s_addr
                        .to_ne_bytes(),
                )),
                libc::AF_INET6 => IpAddr::V6(Ipv6Addr::from(
                    (*(a.ifa_addr as *const libc::sockaddr_in6))
                        .sin6_addr
                        .s6_addr,
                )),
                _ => continue,
            };
            out.push((name.into_owned(), ip));
        }
        libc::freeifaddrs(first);
    }
    Some(out)
}
#[cfg(test)]
fn addresses() -> Option<Vec<(String, IpAddr)>> {
    None
}
fn classify(links: &[Value], a: Option<Vec<(String, IpAddr)>>) -> Value {
    let mut flags = 0u8;
    let mut rx = Some(0u128);
    let mut tx = Some(0u128);
    let mut count = 0;
    for l in links.iter().filter(|l| l["linked"] == true) {
        count += 1;
        for (k, n) in [("rx", &mut rx), ("tx", &mut tx)] {
            *n = n.and_then(|v| Some(v + l[k].as_str()?.parse::<u64>().ok()? as u128));
        }
        if let Some(ref list) = a {
            for (name, ip) in list {
                if l["name"] == name.as_str() && usable(*ip) {
                    flags |= if ip.is_ipv4() { 1 } else { 2 };
                }
            }
        }
    }
    if count == 0 {
        rx = None;
        tx = None;
    }
    json!({"address_mask":if count>0&&a.is_some(){Some(flags)}else{None},"rx_total":rx.map(|v|v.to_string()),"tx_total":tx.map(|v|v.to_string()),"retry_in":null,"reason":null})
}
pub fn summary(links: &[Value]) -> Value {
    classify(
        links,
        if links.iter().any(|l| l["linked"] == true) {
            addresses()
        } else {
            None
        },
    )
}
#[test]
fn families() {
    assert_ne!(libc::AF_INET, libc::AF_INET6);
    let l = json!({"linked":true,"name":"rmnet_data0","rx":"18446744073709551615","tx":"7"});
    let mut unlinked = l.clone();
    unlinked["linked"] = json!(false);
    for (ip, n) in [
        ("::1", 0),
        ("fe80::1", 0),
        ("169.254.1.1", 0),
        ("127.0.0.1", 0),
        ("100.64.0.2", 1),
        ("2001:db8::1", 2),
    ] {
        let a = Some(vec![("rmnet_data0".into(), ip.parse().unwrap())]);
        assert_eq!(
            classify(&[l.clone(), unlinked.clone()], a)["address_mask"],
            n
        );
    }
    let d = classify(
        &[l.clone(), l.clone()],
        Some(vec![
            ("rmnet_data0".into(), IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1))),
            ("rmnet_data0".into(), IpAddr::V6(Ipv6Addr::from(42))),
        ]),
    );
    assert_eq!(d["address_mask"], 3);
    assert_eq!(d["rx_total"], "36893488147419103230");
    assert!(summary(&[l])["address_mask"].is_null());
    assert!(summary(&[unlinked])["rx_total"].is_null());
}
