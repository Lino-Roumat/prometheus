//! Only while this branch is worked on: can other programs' ports be closed by who listens?
#[cfg(windows)]
fn main() {
    use std::{mem, ptr};
    use windows_sys::Win32::{Foundation::HANDLE, NetworkManagement::WindowsFilteringPlatform::*, Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, Security::GetSecurityDescriptorLength};
    let sid = std::env::args().nth(1).unwrap();
    let which: usize = std::env::args().nth(2).unwrap().parse().unwrap();
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        let mut session: FWPM_SESSION0 = mem::zeroed();
        session.flags = FWPM_SESSION_FLAG_DYNAMIC;
        let mut engine: HANDLE = ptr::null_mut();
        println!("open {:x}", FwpmEngineOpen0(ptr::null(), 10, ptr::null(), &session, &mut engine));
        for layer in [FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6] {
            let blob = |sddl: String| {
                let (mut sd, mut size) = (ptr::null_mut(), 0);
                assert!(ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(&sddl).as_ptr(), 1, &mut sd, &mut size) != 0);
                Box::leak(Box::new(FWP_BYTE_BLOB { size: GetSecurityDescriptorLength(sd), data: sd.cast() })) as *mut _
            };
            let is = |field, how, r#type, value| FWPM_FILTER_CONDITION0 { fieldKey: field, matchType: how, conditionValue: FWP_CONDITION_VALUE0 { r#type, Anonymous: value } };
            let loopback = || is(FWPM_CONDITION_FLAGS, FWP_MATCH_FLAGS_ANY_SET, FWP_UINT32, FWP_CONDITION_VALUE0_0 { uint32: FWP_CONDITION_FLAG_IS_LOOPBACK });
            let port = || is(FWPM_CONDITION_IP_LOCAL_PORT, FWP_MATCH_EQUAL, FWP_UINT16, FWP_CONDITION_VALUE0_0 { uint16: 5501 });
            let remote = |sddl: String| is(FWPM_CONDITION_ALE_REMOTE_USER_ID, FWP_MATCH_EQUAL, FWP_SECURITY_DESCRIPTOR_TYPE, FWP_CONDITION_VALUE0_0 { sd: blob(sddl) });
            let local = |sddl: String| is(FWPM_CONDITION_ALE_USER_ID, FWP_MATCH_EQUAL, FWP_SECURITY_DESCRIPTOR_TYPE, FWP_CONDITION_VALUE0_0 { sd: blob(sddl) });
            let mut conditions = match which {
                0 => vec![port()],
                1 => vec![port(), loopback()],
                2 => vec![port(), remote(format!("O:SYG:SYD:(A;;CCRC;;;{sid})"))],
                3 => vec![port(), remote("O:SYG:SYD:(A;;CCRC;;;WD)".into())],
                4 => vec![port(), local(format!("O:SYG:SYD:(D;;CCRC;;;{sid})(A;;CCRC;;;WD)"))],
                5 => vec![port(), local("O:SYG:SYD:(A;;CCRC;;;WD)".into())],
                _ => vec![remote(format!("O:SYG:SYD:(A;;CCRC;;;{sid})")), local(format!("O:SYG:SYD:(D;;CCRC;;;{sid})(A;;CCRC;;;WD)"))],
            };
            let mut name = wide("probe");
            let mut filter: FWPM_FILTER0 = mem::zeroed();
            filter.displayData.name = name.as_mut_ptr();
            filter.layerKey = layer;
            filter.numFilterConditions = conditions.len() as u32;
            filter.filterCondition = conditions.as_mut_ptr();
            filter.action.r#type = FWP_ACTION_BLOCK;
            println!("add {:x}", FwpmFilterAdd0(engine, &filter, ptr::null_mut(), ptr::null_mut()));
        }
        // gone again after this, because the engine was opened for this session only
        std::fs::write("C:\\probe\\on", "").unwrap();
        std::thread::sleep(std::time::Duration::from_secs(25));
    }
}
#[cfg(not(windows))]
fn main() {}
