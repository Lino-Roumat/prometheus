//! Only while this branch is worked on: can other programs' ports be closed by who listens?
#[cfg(windows)]
fn main() {
    use std::{mem, ptr};
    use windows_sys::Win32::{Foundation::HANDLE, NetworkManagement::WindowsFilteringPlatform::*, Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, Security::GetSecurityDescriptorLength};
    let sid = std::env::args().nth(1).unwrap();
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        let mut engine: HANDLE = ptr::null_mut();
        println!("open {:x}", FwpmEngineOpen0(ptr::null(), 10, ptr::null(), ptr::null(), &mut engine));
        for layer in [FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6] {
            let blob = |sddl: String| {
                let (mut sd, mut size) = (ptr::null_mut(), 0);
                assert!(ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(&sddl).as_ptr(), 1, &mut sd, &mut size) != 0);
                Box::leak(Box::new(FWP_BYTE_BLOB { size: GetSecurityDescriptorLength(sd), data: sd.cast() })) as *mut _
            };
            let is = |field, how, r#type, value| FWPM_FILTER_CONDITION0 { fieldKey: field, matchType: how, conditionValue: FWP_CONDITION_VALUE0 { r#type, Anonymous: value } };
            let mut conditions = [
                is(FWPM_CONDITION_ALE_REMOTE_USER_ID, FWP_MATCH_EQUAL, FWP_SECURITY_DESCRIPTOR_TYPE, FWP_CONDITION_VALUE0_0 { sd: blob(format!("O:SYG:SYD:(A;;CCRC;;;{sid})")) }),
                is(FWPM_CONDITION_ALE_USER_ID, FWP_MATCH_EQUAL, FWP_SECURITY_DESCRIPTOR_TYPE, FWP_CONDITION_VALUE0_0 { sd: blob(format!("O:SYG:SYD:(D;;CCRC;;;{sid})(A;;CCRC;;;WD)")) }),
                is(FWPM_CONDITION_FLAGS, FWP_MATCH_FLAGS_ANY_SET, FWP_UINT32, FWP_CONDITION_VALUE0_0 { uint32: FWP_CONDITION_FLAG_IS_LOOPBACK }),
            ];
            let mut name = wide("probe");
            let mut filter: FWPM_FILTER0 = mem::zeroed();
            filter.displayData.name = name.as_mut_ptr();
            filter.layerKey = layer;
            filter.numFilterConditions = conditions.len() as u32;
            filter.filterCondition = conditions.as_mut_ptr();
            filter.action.r#type = FWP_ACTION_BLOCK;
            println!("add {:x}", FwpmFilterAdd0(engine, &filter, ptr::null_mut(), ptr::null_mut()));
        }
    }
}
#[cfg(not(windows))]
fn main() {}
