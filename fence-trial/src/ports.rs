//! Windows' own firewall screen can't stop connections inside the PC. Its engine can, for one account and one port.
use crate::fence::wide;
use std::{mem, ptr};
use windows_sys::Win32::{
    Foundation::HANDLE, NetworkManagement::WindowsFilteringPlatform::*, Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW,
};

/// close <account SID> <port>. Lasts until the PC restarts.
pub fn close(account: &str, port: u16) -> i32 {
    unsafe {
        let mut engine: HANDLE = ptr::null_mut();
        assert_eq!(FwpmEngineOpen0(ptr::null(), 10, ptr::null(), ptr::null(), &mut engine), 0, "open engine");
        let (mut sd, mut size) = (ptr::null_mut(), 0);
        let who = wide(&format!("O:SYG:SYD:(A;;CCRC;;;{account})"));
        assert_ne!(ConvertStringSecurityDescriptorToSecurityDescriptorW(who.as_ptr(), 1, &mut sd, &mut size), 0, "read account");
        let mut blob = FWP_BYTE_BLOB { size, data: sd.cast() };
        let mut conditions = [
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_ALE_USER_ID,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_SECURITY_DESCRIPTOR_TYPE, Anonymous: FWP_CONDITION_VALUE0_0 { sd: &mut blob } },
            },
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_IP_REMOTE_PORT,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: FWP_CONDITION_VALUE0 { r#type: FWP_UINT16, Anonymous: FWP_CONDITION_VALUE0_0 { uint16: port } },
            },
        ];
        let mut name = wide("Prometheus agent: closed port");
        for layer in [FWPM_LAYER_ALE_AUTH_CONNECT_V4, FWPM_LAYER_ALE_AUTH_CONNECT_V6] {
            let mut filter: FWPM_FILTER0 = mem::zeroed();
            filter.displayData.name = name.as_mut_ptr();
            filter.layerKey = layer;
            filter.numFilterConditions = conditions.len() as u32;
            filter.filterCondition = conditions.as_mut_ptr();
            filter.action.r#type = FWP_ACTION_BLOCK;
            let added = FwpmFilterAdd0(engine, &filter, ptr::null_mut(), ptr::null_mut());
            assert_eq!(added, 0, "add filter {added:x}");
        }
        println!("port {port} closed");
        0
    }
}
