//! IT Services' handle on the platform's gate (Ferrum docs/app-contract.md, "Declaring a use"): it calls Telecom's operation
//! that places a call, as IT Services, in the caller's transaction, and no other app can use it.

use ferrum_kernel::vault::Vault;
use ferrum_kernel::{Error, Kernel, Result, Site};
use std::sync::{Arc, Mutex};

/// Each registration's handle, by the site it registered: one process may hold kernels of several registries (a test's
/// side by side), and each kernel accepts only the handle its own registry gave.
static HANDLES: Mutex<Vec<(usize, Vault)>> = Mutex::new(Vec::new());

fn address(site: &Arc<dyn Site>) -> usize {
    Arc::as_ptr(site) as *const () as usize
}

/// Keeps the handle IT Services' registration was given, beside the site it registered with it.
pub(crate) fn remember(site: &Arc<dyn Site>, v: Vault) {
    HANDLES.lock().unwrap_or_else(|e| e.into_inner()).push((address(site), v));
}

/// IT Services' own handle: kept inside this crate, never handed to another.
pub(crate) fn handle(k: &Kernel) -> Result<Vault> {
    let missing = || Error::Unavailable("IT Services was registered without its handle: register it as the server does, hooks.app(\"itsm\", …)".into());
    let at = address(k.hooks.site("itsm").ok_or_else(missing)?);
    let held = HANDLES.lock().unwrap_or_else(|e| e.into_inner());
    held.iter().rev().find(|(a, _)| *a == at).map(|(_, v)| v.clone()).ok_or_else(missing)
}
