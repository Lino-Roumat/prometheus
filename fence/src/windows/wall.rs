//! Keeps the accounts off the network, with the engine under Windows' own firewall. It works whatever the
//! firewall's settings are, and until it is taken down again. Needs an administrator.

use super::api::{descriptor, wide, zero};
use crate::CLOSED_PORTS;
use std::{io, mem, ptr};
use windows_sys::{
    core::GUID,
    Win32::{Foundation::HANDLE, NetworkManagement::WindowsFilteringPlatform::*, Security::GetSecurityDescriptorLength},
};

/// Made up once, so that ours can be found again. The last number tells them apart.
const fn ours(n: u8) -> GUID {
    GUID { data1: 0x7c1f_5b2e, data2: 0x3d64, data3: 0x4c0b, data4: [0x9a, 0x51, 0x70, 0x72, 0x6f, 0x6d, 0x65, n] }
}
const PROVIDER: GUID = ours(0);
const LAYER: GUID = ours(1);
const FIRST: u8 = 10;
/// More than are ever made, so that an older setup is cleaned up too.
const MOST: u8 = 100;
const NOT_FOUND: [u32; 4] = [0x8032_0003, 0x8032_0005, 0x8032_0007, 0x8032_0008];

struct Engine(HANDLE);

impl Engine {
    fn open() -> io::Result<Engine> {
        let mut engine: HANDLE = ptr::null_mut();
        // 10 is Windows' own sign-in
        zero(unsafe { FwpmEngineOpen0(ptr::null(), 10, ptr::null(), ptr::null(), &mut engine) }, "open the network filter")?;
        Ok(Engine(engine))
    }

    fn all_or_nothing(&self, work: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        zero(unsafe { FwpmTransactionBegin0(self.0, 0) }, "begin with the network filter")?;
        match work() {
            Ok(()) => zero(unsafe { FwpmTransactionCommit0(self.0) }, "keep the network filter"),
            Err(e) => {
                unsafe { FwpmTransactionAbort0(self.0) };
                Err(e)
            }
        }
    }

    fn clear(&self) -> io::Result<()> {
        let gone = |r: u32, what: &str| if NOT_FOUND.contains(&r) { Ok(()) } else { zero(r, what) };
        for n in FIRST..MOST {
            gone(unsafe { FwpmFilterDeleteByKey0(self.0, &ours(n)) }, "remove a network filter")?;
        }
        gone(unsafe { FwpmSubLayerDeleteByKey0(self.0, &LAYER) }, "remove the filter group")?;
        gone(unsafe { FwpmProviderDeleteByKey0(self.0, &PROVIDER) }, "remove the filter owner")
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        unsafe { FwpmEngineClose0(self.0) };
    }
}

fn is(field: GUID, how: FWP_MATCH_TYPE, r#type: FWP_DATA_TYPE, value: FWP_CONDITION_VALUE0_0) -> FWPM_FILTER_CONDITION0 {
    FWPM_FILTER_CONDITION0 { fieldKey: field, matchType: how, conditionValue: FWP_CONDITION_VALUE0 { r#type, Anonymous: value } }
}

/// `offline` gets nothing from outside this PC. Neither of the two reaches the model apps on it.
pub fn build(offline: &str, online: &str) -> io::Result<()> {
    let engine = Engine::open()?;
    engine.all_or_nothing(|| unsafe {
        engine.clear()?;
        let mut name = wide("Prometheus: programs of the coding agent");
        let mut provider: FWPM_PROVIDER0 = mem::zeroed();
        provider.providerKey = PROVIDER;
        provider.displayData.name = name.as_mut_ptr();
        provider.flags = FWPM_PROVIDER_FLAG_PERSISTENT;
        zero(FwpmProviderAdd0(engine.0, &provider, ptr::null_mut()), "add the filter owner")?;
        let mut owner = PROVIDER;
        let mut group: FWPM_SUBLAYER0 = mem::zeroed();
        group.subLayerKey = LAYER;
        group.displayData.name = name.as_mut_ptr();
        group.flags = FWPM_SUBLAYER_FLAG_PERSISTENT;
        group.providerKey = &mut owner;
        group.weight = u16::MAX;
        zero(FwpmSubLayerAdd0(engine.0, &group, ptr::null_mut()), "add the filter group")?;

        let mut n = FIRST;
        let mut block = |layer: GUID, account: &str, and: FWPM_FILTER_CONDITION0| -> io::Result<()> {
            let sd = descriptor(&format!("O:SYG:SYD:(A;;CCRC;;;{account})"))?;
            let mut blob = FWP_BYTE_BLOB { size: GetSecurityDescriptorLength(sd), data: sd.cast() };
            let user = is(FWPM_CONDITION_ALE_USER_ID, FWP_MATCH_EQUAL, FWP_SECURITY_DESCRIPTOR_TYPE, FWP_CONDITION_VALUE0_0 { sd: &mut blob });
            let mut conditions = [user, and];
            let mut filter: FWPM_FILTER0 = mem::zeroed();
            filter.filterKey = ours(n);
            filter.displayData.name = name.as_mut_ptr();
            filter.flags = FWPM_FILTER_FLAG_PERSISTENT;
            filter.providerKey = &mut owner;
            filter.layerKey = layer;
            filter.subLayerKey = LAYER;
            filter.numFilterConditions = conditions.len() as u32;
            filter.filterCondition = conditions.as_mut_ptr();
            filter.action.r#type = FWP_ACTION_BLOCK;
            n += 1;
            zero(FwpmFilterAdd0(engine.0, &filter, ptr::null_mut(), ptr::null_mut()), "add a network filter")
        };
        for layer in [FWPM_LAYER_ALE_AUTH_CONNECT_V4, FWPM_LAYER_ALE_AUTH_CONNECT_V6, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6] {
            let away = is(FWPM_CONDITION_FLAGS, FWP_MATCH_FLAGS_NONE_SET, FWP_UINT32, FWP_CONDITION_VALUE0_0 { uint32: FWP_CONDITION_FLAG_IS_LOOPBACK });
            block(layer, offline, away)?;
        }
        for account in [offline, online] {
            for port in CLOSED_PORTS {
                for layer in [FWPM_LAYER_ALE_AUTH_CONNECT_V4, FWPM_LAYER_ALE_AUTH_CONNECT_V6] {
                    block(layer, account, is(FWPM_CONDITION_IP_REMOTE_PORT, FWP_MATCH_EQUAL, FWP_UINT16, FWP_CONDITION_VALUE0_0 { uint16: *port }))?;
                }
            }
        }
        Ok(())
    })
}

pub fn take_down() -> io::Result<()> {
    let engine = Engine::open()?;
    engine.all_or_nothing(|| engine.clear())
}
