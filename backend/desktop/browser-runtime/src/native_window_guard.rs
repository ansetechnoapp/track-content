//! Keep CEF's normal Chrome windows private until their child host is verified.
//! Chrome-owned transient dialogs follow the visibility of their browser host.
//!
//! Chrome style constructs its HWND after OnAfterCreated and can show it before
//! a posted task can attach it. A hook on this UI thread installs the visibility
//! guard before WM_NCCREATE, including for Chrome commands and profile restore.
use crate::protocol::PresentationPhase;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};
use windows_sys::Win32::{
    Foundation::{GetLastError, HWND, LPARAM, LRESULT, SetLastError, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const SUBCLASS_ID: usize = 0x5443_4345;

#[derive(Clone, Copy)]
struct Binding {
    viewport: usize,
    phase: PresentationPhase,
    detached: bool,
}

pub fn bind_detached(
    window: HWND,
    owner: HWND,
    owner_pid: u32,
    phase: PresentationPhase,
) -> Result<(), String> {
    let known = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return false;
        };
        if state.owner != owner as usize || state.owner_pid != owner_pid {
            return false;
        }
        let Some(binding) = state.windows.get_mut(&(window as usize)) else {
            return false;
        };
        *binding = Binding {
            viewport: 0,
            phase,
            detached: true,
        };
        true
    });
    if !known || !detached_owner_is_valid(window, owner, owner_pid) {
        suspend(window);
        return Err("La fenêtre CEF autonome n’est pas possédée par le Desktop.".into());
    }
    if phase == PresentationPhase::Visible && may_show(window) {
        // SAFETY: The guard verified this CEF HWND is top-level and owned by
        // the Desktop before allowing the autonomous browser window to show.
        unsafe {
            ShowWindow(window, SW_SHOWNOACTIVATE);
        }
    } else {
        suspend(window);
    }
    Ok(())
}

pub fn set_detached_phase(window: HWND, phase: PresentationPhase) {
    STATE.with(|state| {
        if let Some(binding) = state
            .borrow_mut()
            .as_mut()
            .and_then(|state| state.windows.get_mut(&(window as usize)))
            && binding.detached
        {
            binding.phase = phase;
        }
    });
    // SAFETY: The handle is an already registered CEF window.
    unsafe {
        if phase == PresentationPhase::Visible && may_show(window) {
            ShowWindow(window, SW_SHOWNOACTIVATE);
        } else {
            ShowWindow(window, SW_HIDE);
        }
    }
}

#[derive(Clone, Copy)]
struct TransientBinding {
    owner: usize,
    requested_visible: bool,
    hidden_by_surface: bool,
}

struct State {
    owner: usize,
    owner_pid: u32,
    windows: HashMap<usize, Binding>,
    transients: HashMap<usize, TransientBinding>,
}

thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }
thread_local! { static HIDING_TRANSIENTS: Cell<bool> = const { Cell::new(false) }; }

pub struct Guard(HHOOK);

impl Guard {
    pub fn install(owner: HWND, owner_pid: u32) -> Result<Self, String> {
        if !valid_owner(owner, owner_pid) {
            return Err("La fenêtre propriétaire CEF est indisponible.".into());
        }
        STATE.with(|state| {
            *state.borrow_mut() = Some(State {
                owner: owner as usize,
                owner_pid,
                windows: HashMap::new(),
                transients: HashMap::new(),
            });
        });
        // SAFETY: The hook covers only this component's current UI thread. Its
        // code remains loaded until CEF shutdown and Guard::drop have completed.
        let hook = unsafe {
            SetWindowsHookExW(
                WH_CBT,
                Some(before_window),
                std::ptr::null_mut(),
                GetCurrentThreadId(),
            )
        };
        if hook.is_null() {
            STATE.with(|state| *state.borrow_mut() = None);
            return Err(format!(
                "Protection des fenêtres CEF impossible : {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(Self(hook))
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        // SAFETY: CEF has already shut down on this thread. Any surviving HWND
        // in this map belongs to this component; never subclass the Desktop.
        unsafe {
            UnhookWindowsHookEx(self.0);
            let (windows, transients) = STATE.with(|state| {
                state
                    .borrow_mut()
                    .take()
                    .map(|state| (state.windows, state.transients))
                    .unwrap_or_default()
            });
            for window in windows.keys().chain(transients.keys()) {
                if IsWindow(*window as HWND) != 0 {
                    ShowWindow(*window as HWND, SW_HIDE);
                    RemoveWindowSubclass(*window as HWND, Some(window_proc), SUBCLASS_ID);
                }
            }
        }
    }
}

fn valid_owner(owner: HWND, owner_pid: u32) -> bool {
    let mut actual = 0;
    // SAFETY: Queries tolerate stale HWNDs and write only to this local PID.
    unsafe {
        IsWindow(owner) != 0
            && GetWindowThreadProcessId(owner, &mut actual) != 0
            && actual == owner_pid
    }
}

/// Only the viewport owner may release a window after attaching and placing it.
pub fn bind(
    window: HWND,
    viewport: HWND,
    owner: HWND,
    owner_pid: u32,
    phase: PresentationPhase,
) -> Result<(), String> {
    let known = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return false;
        };
        if state.owner != owner as usize || state.owner_pid != owner_pid {
            return false;
        }
        let Some(binding) = state.windows.get_mut(&(window as usize)) else {
            return false;
        };
        *binding = Binding {
            viewport: viewport as usize,
            phase,
            detached: false,
        };
        true
    });
    if !known || !attached(window) {
        suspend(window);
        return Err("La fenêtre CEF n’a pas été créée sous la protection de son hôte.".into());
    }
    if phase != PresentationPhase::Visible {
        hide_transients(window);
    }
    Ok(())
}

pub fn suspend(window: HWND) {
    STATE.with(|state| {
        if let Some(state) = state.borrow_mut().as_mut()
            && let Some(binding) = state.windows.get_mut(&(window as usize))
        {
            binding.phase = PresentationPhase::Hidden;
        }
    });
    hide_transients(window);
    // SAFETY: Callers supply only a CEF HWND; stale handles are ignored.
    unsafe {
        ShowWindow(window, SW_HIDE);
    }
}

/// Diagnostic accessor for the guarded presentation phase of a Chrome HWND.
#[allow(dead_code)]
pub fn phase(window: HWND) -> Option<PresentationPhase> {
    STATE.with(|state| {
        state
            .borrow()
            .as_ref()?
            .windows
            .get(&(window as usize))
            .map(|binding| binding.phase)
    })
}

/// Restore native Chromium dialogs only after their browser surface is visible.
pub fn resume_transients(window: HWND) {
    let mut transients = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return Vec::new();
        };
        if !state
            .windows
            .get(&(window as usize))
            .is_some_and(|binding| binding.phase == PresentationPhase::Visible)
        {
            return Vec::new();
        }
        state
            .transients
            .iter()
            .filter_map(|(handle, binding)| {
                (binding.hidden_by_surface
                    && binding.requested_visible
                    && root_for_handle(state, binding.owner) == Some(window as usize))
                .then_some((*handle, transient_depth(state, *handle)))
            })
            .collect::<Vec<_>>()
    });
    transients.sort_by_key(|(_, depth)| *depth);
    // SAFETY: These are owned CEF transient HWNDs and the browser viewport has
    // already been placed and shown by native_viewport::display.
    unsafe {
        for (handle, _) in transients {
            let transient = handle as HWND;
            if IsWindow(transient) != 0 && may_show(transient) {
                ShowWindow(transient, SW_SHOWNOACTIVATE);
                if IsWindowVisible(transient) != 0 {
                    STATE.with(|state| {
                        if let Some(binding) = state
                            .borrow_mut()
                            .as_mut()
                            .and_then(|state| state.transients.get_mut(&(transient as usize)))
                        {
                            binding.hidden_by_surface = false;
                        }
                    });
                }
            }
        }
    }
}

fn attached(window: HWND) -> bool {
    let binding = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        state
            .windows
            .get(&(window as usize))
            .map(|binding| (*binding, state.owner, state.owner_pid))
    });
    let Some((binding, owner, owner_pid)) = binding else {
        return false;
    };
    let mut pid = 0;
    // SAFETY: Only our current-thread Chrome HWND and its verified host chain
    // are queried. A detached or destroyed parent immediately fails closed.
    unsafe {
        if binding.detached {
            detached_owner_is_valid(window, owner as HWND, owner_pid)
        } else {
            binding.viewport != 0
                && valid_owner(owner as HWND, owner_pid)
                && IsWindow(binding.viewport as HWND) != 0
                && GetWindowThreadProcessId(window, &mut pid) != 0
                && pid == std::process::id()
                && GetParent(window) == binding.viewport as HWND
                && GetParent(binding.viewport as HWND) == owner as HWND
                && GetWindowLongPtrW(window, GWL_STYLE) as u32 & WS_CHILD != 0
        }
    }
}

fn detached_owner_is_valid(window: HWND, owner: HWND, owner_pid: u32) -> bool {
    let mut pid = 0;
    // SAFETY: These checks read only the registered CEF and Desktop HWNDs.
    unsafe {
        IsWindow(window) != 0
            && valid_owner(owner, owner_pid)
            && GetWindowThreadProcessId(window, &mut pid) != 0
            && pid == std::process::id()
            && GetWindow(window, GW_OWNER) == owner
            && GetWindowLongPtrW(window, GWL_STYLE) as u32 & WS_CHILD == 0
    }
}

fn root_for_handle(state: &State, handle: usize) -> Option<usize> {
    let mut current = handle;
    for _ in 0..=state.transients.len() {
        if state.windows.contains_key(&current) {
            return Some(current);
        }
        if let Some(root) = state
            .windows
            .iter()
            .find_map(|(root, binding)| (binding.viewport == current).then_some(*root))
        {
            return Some(root);
        }
        let transient = state.transients.get(&current)?;
        current = transient.owner;
    }
    None
}

fn transient_depth(state: &State, handle: usize) -> usize {
    let mut current = handle;
    let mut depth = 0;
    while let Some(transient) = state.transients.get(&current) {
        depth += 1;
        current = transient.owner;
        if depth > state.transients.len() {
            break;
        }
    }
    depth
}

fn phase_allows_root_show(phase: PresentationPhase, parent_active: bool) -> bool {
    phase == PresentationPhase::Visible && parent_active
}

fn parent_allows_child_show(is_window: bool, is_visible: bool, is_iconic: bool) -> bool {
    is_window && is_visible && !is_iconic
}

fn parent_window_allows_child_show(parent: HWND) -> bool {
    // SAFETY: The owner HWND belongs to the Desktop process and the queries are read-only.
    unsafe {
        let is_window = IsWindow(parent) != 0;
        let is_visible = is_window && IsWindowVisible(parent) != 0;
        let is_iconic = is_window && IsIconic(parent) != 0;
        parent_allows_child_show(is_window, is_visible, is_iconic)
    }
}

fn may_show(window: HWND) -> bool {
    let visibility = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        let parent_active = parent_window_allows_child_show(state.owner as HWND);
        if let Some(binding) = state.windows.get(&(window as usize)) {
            return Some((
                phase_allows_root_show(binding.phase, parent_active) && attached(window),
                None,
            ));
        }
        let transient = state.transients.get(&(window as usize))?;
        let root = root_for_handle(state, transient.owner)?;
        let root_window = root as HWND;
        let root_visible = state
            .windows
            .get(&root)
            .is_some_and(|binding| phase_allows_root_show(binding.phase, parent_active))
            && attached(root_window);
        Some((root_visible, Some(transient.owner as HWND)))
    });
    let Some((root_visible, owner)) = visibility else {
        return false;
    };
    if !root_visible {
        return false;
    }
    if let Some(owner) = owner {
        // SAFETY: The HWND was recorded as a CEF-owned transient at creation.
        unsafe { IsWindow(owner) != 0 && IsWindowVisible(owner) != 0 }
    } else {
        true
    }
}

fn may_activate(window: HWND) -> bool {
    let root = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        root_for_handle(state, window as usize)
    });
    let Some(root) = root else {
        return false;
    };
    STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .and_then(|state| state.windows.get(&root))
            .is_some_and(|binding| binding.phase == PresentationPhase::Visible)
    }) && may_show(window)
}

fn forget(window: HWND) {
    STATE.with(|state| {
        if let Some(state) = state.borrow_mut().as_mut() {
            state.windows.remove(&(window as usize));
            state.transients.remove(&(window as usize));
        }
    });
    // SAFETY: This removes only the subclass installed for this CEF HWND.
    unsafe { RemoveWindowSubclass(window, Some(window_proc), SUBCLASS_ID) };
}

fn hide_transients(window: HWND) {
    let mut transients = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return Vec::new();
        };
        let transients = state
            .transients
            .iter()
            .filter_map(|(handle, binding)| {
                (binding.requested_visible
                    && root_for_handle(state, binding.owner) == Some(window as usize))
                .then_some((*handle, transient_depth(state, *handle)))
            })
            .collect::<Vec<_>>();
        for (handle, _) in &transients {
            if let Some(binding) = state.transients.get_mut(handle) {
                binding.hidden_by_surface = true;
            }
        }
        transients
    });
    // Hide nested transient owners before their parents. The callback marks
    // these hide requests as host-driven so Chromium state remains resumable.
    transients.sort_by_key(|(_, depth)| std::cmp::Reverse(*depth));
    HIDING_TRANSIENTS.with(|hiding| {
        let previous = hiding.replace(true);
        // SAFETY: The handles are CEF-owned transients on the current UI thread.
        unsafe {
            for (handle, _) in transients {
                let transient = handle as HWND;
                if IsWindow(transient) != 0 {
                    ShowWindow(transient, SW_HIDE);
                }
            }
        }
        hiding.set(previous);
    });
}

unsafe fn set_long(window: HWND, index: i32, value: isize) -> bool {
    // SAFETY: Called only for Chrome HWNDs created on this thread.
    unsafe {
        SetLastError(0);
        SetWindowLongPtrW(window, index, value) != 0 || GetLastError() == 0
    }
}

unsafe extern "system" fn before_window(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: WH_CBT invokes this callback on our UI thread. At CREATEWND the
    // HWND and CBT_CREATEWNDW live for this callback, before WM_NCCREATE.
    unsafe {
        let window = wparam as HWND;
        if code == HCBT_CREATEWND as i32 && lparam != 0 {
            let creation = &mut *(lparam as *mut CBT_CREATEWNDW);
            if !creation.lpcs.is_null() {
                let spec = &mut *creation.lpcs;
                let owner = STATE.with(|state| {
                    state
                        .borrow()
                        .as_ref()
                        .map(|state| (state.owner, state.owner_pid))
                });
                let mut class = [0u16; 96];
                let length = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32);
                let chrome_root = length > 0
                    && String::from_utf16_lossy(&class[..length as usize]).starts_with("Chrome_WidgetWin_")
                    && spec.style as u32 & WS_CHILD == 0
                    // Browser and OAuth Browser windows are requested with a
                    // null CefWindowInfo parent. Chrome-owned dialogs are
                    // captured separately below and follow their browser's
                    // visibility instead of outliving its embedded surface.
                    && owner.is_some_and(|(owner, _)| spec.hwndParent.is_null() || spec.hwndParent == owner as HWND);
                let transient_parent = (!chrome_root && spec.style as u32 & WS_CHILD == 0)
                    .then_some(spec.hwndParent as usize)
                    .filter(|parent| *parent != 0)
                    .filter(|parent| {
                        STATE.with(|state| {
                            state
                                .borrow()
                                .as_ref()
                                .is_some_and(|state| root_for_handle(state, *parent).is_some())
                        })
                    });
                if chrome_root || transient_parent.is_some() {
                    let is_transient = transient_parent.is_some();
                    let Some((owner, owner_pid)) = owner else {
                        return 1;
                    };
                    if !valid_owner(owner as HWND, owner_pid) {
                        return 1;
                    }
                    STATE.with(|state| {
                        if let Some(state) = state.borrow_mut().as_mut() {
                            if let Some(parent) = transient_parent {
                                state.transients.insert(
                                    window as usize,
                                    TransientBinding {
                                        owner: parent,
                                        requested_visible: spec.style as u32 & WS_VISIBLE != 0,
                                        hidden_by_surface: false,
                                    },
                                );
                            } else {
                                state.windows.insert(
                                    window as usize,
                                    Binding {
                                        viewport: 0,
                                        phase: PresentationPhase::Hidden,
                                        detached: false,
                                    },
                                );
                            }
                        }
                    });
                    if SetWindowSubclass(window, Some(window_proc), SUBCLASS_ID, owner) == 0 {
                        STATE.with(|state| {
                            if let Some(state) = state.borrow_mut().as_mut() {
                                state.windows.remove(&(window as usize));
                                state.transients.remove(&(window as usize));
                            }
                        });
                        return 1;
                    }
                    if !is_transient {
                        // Keep parent_window null in CefWindowInfo: assigning it
                        // there changes Chrome's Browser type and removes bookmarks.
                        // The HWND owner is established before the first show instead.
                        spec.style = (spec.style as u32 & !WS_VISIBLE) as i32;
                        spec.dwExStyle = (spec.dwExStyle & !WS_EX_APPWINDOW) | WS_EX_TOOLWINDOW;
                        if !set_long(
                            window,
                            GWL_STYLE,
                            (GetWindowLongPtrW(window, GWL_STYLE) as u32 & !WS_VISIBLE) as isize,
                        ) || !set_long(window, GWL_EXSTYLE, spec.dwExStyle as isize)
                            || !set_long(window, GWLP_HWNDPARENT, owner as isize)
                        {
                            forget(window);
                            return 1;
                        }
                    } else if !may_show(window) {
                        spec.style = (spec.style as u32 & !WS_VISIBLE) as i32;
                        STATE.with(|state| {
                            if let Some(binding) = state
                                .borrow_mut()
                                .as_mut()
                                .and_then(|state| state.transients.get_mut(&(window as usize)))
                            {
                                binding.hidden_by_surface = true;
                            }
                        });
                    }
                }
            }
        } else if code == HCBT_ACTIVATE as i32 {
            let guarded = STATE.with(|state| {
                state.borrow().as_ref().is_some_and(|state| {
                    state.windows.contains_key(&(window as usize))
                        || state.transients.contains_key(&(window as usize))
                })
            });
            if guarded && !may_activate(window) {
                STATE.with(|state| {
                    let mut state = state.borrow_mut();
                    if let Some(binding) = state
                        .as_mut()
                        .and_then(|state| state.transients.get_mut(&(window as usize)))
                    {
                        binding.requested_visible = true;
                        binding.hidden_by_surface = true;
                    }
                });
                return 1;
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    owner: usize,
) -> LRESULT {
    // SAFETY: Installed before WM_NCCREATE on a current-thread CEF Chrome HWND.
    // All pointers below are Win32 message parameters valid for this dispatch.
    unsafe {
        match message {
            WM_WINDOWPOSCHANGING if lparam != 0 => {
                // CEF's later-installed subclass handles its transition first.
                // Apply the hosting policy last; Windows consumes WINDOWPOS
                // after the complete subclass chain returns.
                let result = DefSubclassProc(window, message, wparam, lparam);
                let position = &mut *(lparam as *mut WINDOWPOS);
                let transient = STATE
                    .with(|state| {
                        let mut state = state.borrow_mut();
                        let binding = state.as_mut()?.transients.get_mut(&(window as usize))?;
                        let hiding_by_surface = HIDING_TRANSIENTS.with(Cell::get);
                        if position.flags & SWP_SHOWWINDOW != 0 {
                            binding.requested_visible = true;
                            binding.hidden_by_surface = false;
                        } else if position.flags & SWP_HIDEWINDOW != 0 && !hiding_by_surface {
                            binding.requested_visible = false;
                            binding.hidden_by_surface = false;
                        }
                        Some(())
                    })
                    .is_some();
                if !may_show(window) {
                    if transient {
                        STATE.with(|state| {
                            if let Some(binding) = state
                                .borrow_mut()
                                .as_mut()
                                .and_then(|state| state.transients.get_mut(&(window as usize)))
                                && binding.requested_visible
                            {
                                binding.hidden_by_surface = true;
                            }
                        });
                    }
                    position.flags =
                        (position.flags & !SWP_SHOWWINDOW) | SWP_HIDEWINDOW | SWP_NOACTIVATE;
                }
                return result;
            }
            WM_STYLECHANGING if lparam != 0 => {
                // Preserve Chromium's own style transition, then make our
                // containment and taskbar rules the final STYLESTRUCT values.
                let result = DefSubclassProc(window, message, wparam, lparam);
                let style = &mut *(lparam as *mut STYLESTRUCT);
                if wparam as i32 == GWL_EXSTYLE {
                    let root = STATE.with(|state| {
                        state
                            .borrow()
                            .as_ref()
                            .is_some_and(|state| state.windows.contains_key(&(window as usize)))
                    });
                    if root {
                        style.styleNew = (style.styleNew & !WS_EX_APPWINDOW) | WS_EX_TOOLWINDOW;
                    }
                } else if wparam as i32 == GWL_STYLE {
                    let wants_visible = style.styleNew & WS_VISIBLE != 0;
                    let can_show = may_show(window);
                    let transient = STATE
                        .with(|state| {
                            let mut state = state.borrow_mut();
                            let binding = state.as_mut()?.transients.get_mut(&(window as usize))?;
                            let hiding_by_surface = HIDING_TRANSIENTS.with(Cell::get);
                            if wants_visible {
                                binding.requested_visible = true;
                                binding.hidden_by_surface = !can_show;
                            } else if !hiding_by_surface {
                                binding.requested_visible = false;
                                binding.hidden_by_surface = false;
                            }
                            Some(())
                        })
                        .is_some();
                    let hosted = STATE.with(|state| {
                        state
                            .borrow()
                            .as_ref()
                            .and_then(|state| state.windows.get(&(window as usize)))
                            .is_some_and(|binding| binding.viewport != 0)
                    });
                    if hosted {
                        // Chrome frame/fullscreen changes cannot turn the
                        // verified child back into an independent window.
                        style.styleNew = (style.styleNew
                            & !(WS_POPUP
                                | WS_CAPTION
                                | WS_THICKFRAME
                                | WS_SYSMENU
                                | WS_MINIMIZEBOX
                                | WS_MAXIMIZEBOX))
                            | WS_CHILD
                            | WS_CLIPSIBLINGS;
                    }
                    if !can_show {
                        style.styleNew &= !WS_VISIBLE;
                        if transient {
                            STATE.with(|state| {
                                if let Some(binding) = state
                                    .borrow_mut()
                                    .as_mut()
                                    .and_then(|state| state.transients.get_mut(&(window as usize)))
                                    && binding.requested_visible
                                {
                                    binding.hidden_by_surface = true;
                                }
                            });
                        }
                    }
                }
                return result;
            }
            WM_NCCREATE => {
                let result = DefSubclassProc(window, message, wparam, lparam);
                let is_transient = STATE.with(|state| {
                    state
                        .borrow()
                        .as_ref()
                        .is_some_and(|state| state.transients.contains_key(&(window as usize)))
                });
                if result != 0
                    && !is_transient
                    && !set_long(window, GWLP_HWNDPARENT, owner as isize)
                {
                    return 0;
                }
                return result;
            }
            WM_NCDESTROY => {
                forget(window);
            }
            _ => {}
        }
        DefSubclassProc(window, message, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::{parent_allows_child_show, phase_allows_root_show};
    use crate::protocol::PresentationPhase;

    #[test]
    fn chrome_root_cannot_show_until_presentation_and_parent_are_visible() {
        assert!(!phase_allows_root_show(PresentationPhase::Hidden, true));
        assert!(!phase_allows_root_show(PresentationPhase::Preparing, true));
        assert!(!phase_allows_root_show(PresentationPhase::Visible, false));
        assert!(phase_allows_root_show(PresentationPhase::Visible, true));
    }

    #[test]
    fn hidden_or_minimized_parent_blocks_chrome_and_transient_windows() {
        assert!(!parent_allows_child_show(false, false, false));
        assert!(!parent_allows_child_show(true, false, false));
        assert!(!parent_allows_child_show(true, true, true));
        assert!(parent_allows_child_show(true, true, false));
    }
}
