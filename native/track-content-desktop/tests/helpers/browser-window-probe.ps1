param(
    [Parameter(Mandatory = $true)][string]$Directory,
    [ValidateRange(30, 3600)][int]$TimeoutSeconds = 240
)
$ErrorActionPreference = 'Stop'
if (-not [IO.Path]::IsPathRooted($Directory) -or -not (Test-Path -LiteralPath $Directory -PathType Container)) {
    throw 'An existing absolute probe directory is required.'
}
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing,System.Core -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Collections.Concurrent;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;

public static class BrowserWindowProbe {
    public class WindowInfo {
        public string observed_at, event_received_at, source, class_name;
        public long hwnd, parent, root, owner, style, ex_style;
        public int pid, x, y, width, height;
        public int[] ancestry;
        public bool visible, child, taskbar_eligible, autonomous;
    }
    public class ProcessInfo {
        public int pid, parent_pid;
        public long started_ticks;
        public double cpu_seconds;
        public string executable;
        public bool alive;
    }
    public class CaptureInfo {
        public string path, screen_path;
        public long hwnd, foreground_hwnd, hit_root_hwnd, capture_surface_hwnd;
        public string capture_surface_class;
        public int foreground_pid, hit_root_pid, screen_fixture_green_pixels;
        public bool root_printed;
        public int width, height, fixture_green_pixels;
        public long[] printed_children;
    }
    class EventNotice { public long hwnd; public uint ev; public string received_at; }
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int left, top, right, bottom; }
    [StructLayout(LayoutKind.Sequential)] struct POINT { public int x, y; }
    [StructLayout(LayoutKind.Sequential)] struct FILETIME { public uint low, high; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct PROCESSENTRY32 {
        public uint size, usage, pid;
        public IntPtr heap;
        public uint module, threads, parent;
        public int priority;
        public uint flags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst=260)] public string name;
    }
    delegate bool EnumProc(IntPtr hwnd, IntPtr arg);
    delegate void WinEventProc(IntPtr hook, uint ev, IntPtr hwnd, int idObject, int idChild, uint thread, uint ms);
    [DllImport("user32.dll")] static extern IntPtr SetWinEventHook(uint first, uint last, IntPtr module, WinEventProc callback, uint process, uint thread, uint flags);
    [DllImport("user32.dll")] static extern bool UnhookWinEvent(IntPtr hook);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr arg);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc callback, IntPtr arg);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder text, int size);
    [DllImport("user32.dll")] static extern IntPtr GetParent(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr hwnd, uint flag);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] static extern bool AttachThreadInput(uint attach, uint attachTo, bool attachState);
    [DllImport("user32.dll")] static extern bool BringWindowToTop(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr SetActiveWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT point);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr hwnd, ref POINT point);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr hwnd, uint command);
    [DllImport("user32.dll", EntryPoint="GetWindowLongPtrW")] static extern IntPtr GetWindowLongPtr(IntPtr hwnd, int index);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool IsWindow(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hwnd, int command);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr hwnd, IntPtr dc, uint flags);
    [DllImport("user32.dll", SetLastError=true)] static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr wparam, IntPtr lparam);
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("kernel32.dll")] static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] static extern bool Process32FirstW(IntPtr snapshot, ref PROCESSENTRY32 entry);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] static extern bool Process32NextW(IntPtr snapshot, ref PROCESSENTRY32 entry);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll", EntryPoint="QueryFullProcessImageNameW", CharSet=CharSet.Unicode, ExactSpelling=true, SetLastError=true)]
    static extern bool QueryFullProcessImageName(IntPtr process, uint flags, StringBuilder path, ref uint size);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool GetProcessTimes(IntPtr process, out FILETIME created, out FILETIME exited, out FILETIME kernel, out FILETIME user);
    [DllImport("kernel32.dll", SetLastError=true)] static extern uint WaitForSingleObject(IntPtr handle, uint milliseconds);
    [DllImport("kernel32.dll", SetLastError=true)] static extern bool TerminateProcess(IntPtr process, uint exitCode);
    const uint PROCESS_QUERY_LIMITED_INFORMATION=0x1000, SYNCHRONIZE=0x100000, PROCESS_TERMINATE=1, WAIT_TIMEOUT=258;
    static bool FocusWindow(IntPtr hwnd) {
        var foreground=GetForegroundWindow();
        if(foreground==hwnd)return true;
        uint targetPid, foregroundPid;
        uint targetThread=GetWindowThreadProcessId(hwnd,out targetPid);
        uint foregroundThread=foreground==IntPtr.Zero?0:GetWindowThreadProcessId(foreground,out foregroundPid);
        uint currentThread=GetCurrentThreadId();
        bool attachedForeground=false, attachedTarget=false;
        try {
            if(foregroundThread!=0 && foregroundThread!=currentThread)
                attachedForeground=AttachThreadInput(currentThread,foregroundThread,true);
            if(targetThread!=0 && targetThread!=currentThread && targetThread!=foregroundThread)
                attachedTarget=AttachThreadInput(currentThread,targetThread,true);
            for(int attempt=0;attempt<5;attempt++) {
                if(IsIconic(hwnd))ShowWindow(hwnd,9);
                BringWindowToTop(hwnd);
                SetForegroundWindow(hwnd);
                SetActiveWindow(hwnd);
                if(GetForegroundWindow()==hwnd)return true;
                System.Threading.Thread.Sleep(80);
            }
            return GetForegroundWindow()==hwnd;
        } finally {
            if(attachedTarget)AttachThreadInput(currentThread,targetThread,false);
            if(attachedForeground)AttachThreadInput(currentThread,foregroundThread,false);
        }
    }
    static readonly List<WindowInfo> pending = new List<WindowInfo>();
    static readonly ConcurrentQueue<EventNotice> eventQueue = new ConcurrentQueue<EventNotice>();
    static readonly ConcurrentQueue<string> callbackErrors = new ConcurrentQueue<string>();
    static readonly HashSet<int> roots = new HashSet<int>();
    static readonly Dictionary<int,long> rootBirths = new Dictionary<int,long>();
    static readonly Dictionary<int, ProcessInfo> owned = new Dictionary<int, ProcessInfo>();
    static Dictionary<int, int> parents = new Dictionary<int, int>();
    static readonly List<IntPtr> hooks = new List<IntPtr>();
    static WinEventProc callback;
    static int currentRoot;
    static IntPtr currentRootWindow;

    public static void Start() {
        SetProcessDPIAware();
        callback = (hook, ev, hwnd, obj, child, thread, ms) => {
            // Never query process images, enumerate processes or inspect
            // windows inside an unmanaged callback. Those operations can pump
            // messages and reenter this callback while shared state is changing.
            try {
                if (hwnd != IntPtr.Zero && obj == 0 && child == 0)
                    eventQueue.Enqueue(new EventNotice { hwnd=hwnd.ToInt64(), ev=ev, received_at=DateTime.UtcNow.ToString("o") });
            } catch(Exception error) { CallbackError("WinEvent", error); }
        };
        // EVENT_OBJECT_CREATE/DESTROY and SHOW/HIDE are separate hooks. Install
        // before the fixture GUI is spawned; polling supplements these hooks.
        hooks.Add(SetWinEventHook(0x8000, 0x8001, IntPtr.Zero, callback, 0, 0, 0));
        hooks.Add(SetWinEventHook(0x8002, 0x8003, IntPtr.Zero, callback, 0, 0, 0));
        if (hooks.Any(h => h == IntPtr.Zero)) throw new Exception("SetWinEventHook failed.");
        RefreshProcesses();
    }
    public static void Stop() { foreach (var hook in hooks) UnhookWinEvent(hook); hooks.Clear(); }
    static void CallbackError(string callbackName, Exception error) {
        callbackErrors.Enqueue(DateTime.UtcNow.ToString("o") + " " + callbackName + ": " + error.ToString());
    }
    public static string[] DrainCallbackErrors() {
        var result=new List<string>(); string error;
        while(callbackErrors.TryDequeue(out error)) result.Add(error);
        return result.ToArray();
    }
    public static void Pump() {
        try {
            Application.DoEvents();
            if(eventQueue.IsEmpty)return;
            RefreshProcesses();
            EventNotice notice;
            while(eventQueue.TryDequeue(out notice)) {
                try {
                    var info=Inspect(new IntPtr(notice.hwnd),"WinEvent:"+notice.ev.ToString("X"));
                    info.event_received_at=notice.received_at;
                    // observed_at is deliberately the later inspection time; do not
                    // claim Win32 state was sampled inside the WinEvent callback.
                    if(info.class_name=="Chrome_WidgetWin_1")pending.Add(info);
                } catch(Exception error) { CallbackError("WinEvent deferred inspection",error); }
            }
        } catch(Exception error) { CallbackError("Pump",error); throw; }
    }
    static int[] Ancestry(int pid) {
        var chain = new List<int>();
        for (int i=0; pid>0 && i<64 && !chain.Contains(pid); i++) {
            chain.Add(pid);
            int parent;
            if (!parents.TryGetValue(pid, out parent)) break;
            pid = parent;
        }
        return chain.ToArray();
    }
    static bool HasVerifiedRootAncestry(ProcessInfo candidate, HashSet<int> verifiedRoots) {
        // ParentProcessId is only a PID, so Windows can report an unrelated
        // process after that PID has been reused. Validate every live edge by
        // creation time before adopting a process into the fixture tree.
        var current=candidate;
        var seen=new HashSet<int>();
        for(int i=0;i<64;i++) {
            if(current==null || !seen.Add(current.pid))return false;
            long rootBirth;
            if(verifiedRoots.Contains(current.pid))
                return rootBirths.TryGetValue(current.pid,out rootBirth)&&current.started_ticks==rootBirth;
            int parentPid;
            if(!parents.TryGetValue(current.pid,out parentPid)||parentPid<1||parentPid==current.pid)return false;
            int grandparentPid;
            if(!parents.TryGetValue(parentPid,out grandparentPid))grandparentPid=0;
            ProcessInfo parent;
            if(!ReadIdentity(parentPid,grandparentPid,out parent)||!parent.alive)return false;
            if(current.started_ticks<parent.started_ticks)return false;
            current=parent;
        }
        return false;
    }
    static bool IsVerifiedOwnedDescendantOfCurrentRoot(int pid) {
        if(pid<1 || pid==currentRoot)return false;
        long rootBirth;
        ProcessInfo root;
        if(!rootBirths.TryGetValue(currentRoot,out rootBirth)
            ||!ReadIdentity(currentRoot,0,out root)||!root.alive||root.started_ticks!=rootBirth)return false;
        ProcessInfo recorded;
        if(!owned.TryGetValue(pid,out recorded)||!recorded.alive)return false;
        int parentPid;
        if(!parents.TryGetValue(pid,out parentPid))return false;
        ProcessInfo current;
        if(!ReadIdentity(pid,parentPid,out current)||!current.alive||!SameIdentity(current,recorded))return false;
        return HasVerifiedRootAncestry(current,new HashSet<int>{currentRoot});
    }
    static bool ReadIdentity(IntPtr handle, int pid, int parentPid, out ProcessInfo info) {
        info=null;
        if(handle==IntPtr.Zero || WaitForSingleObject(handle,0)!=WAIT_TIMEOUT)return false;
        FILETIME created,exited,kernel,user;
        if(!GetProcessTimes(handle,out created,out exited,out kernel,out user))return false;
        var image=new StringBuilder(32768); uint size=(uint)image.Capacity;
        if(!QueryFullProcessImageName(handle,0,image,ref size) || size==0)return false;
        long fileTime=((long)created.high<<32)|created.low;
        info=new ProcessInfo { pid=pid,parent_pid=parentPid,started_ticks=DateTime.FromFileTimeUtc(fileTime).Ticks,
            cpu_seconds=((((long)kernel.high<<32)|kernel.low)+(((long)user.high<<32)|user.low))/10000000.0,
            executable=image.ToString(),alive=WaitForSingleObject(handle,0)==WAIT_TIMEOUT };
        return true;
    }
    static bool ReadIdentity(int pid, int parentPid, out ProcessInfo info) {
        info=null;
        var handle=OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION|SYNCHRONIZE,false,(uint)pid);
        if(handle==IntPtr.Zero)return false;
        try{return ReadIdentity(handle,pid,parentPid,out info);}finally{CloseHandle(handle);}
    }
    static bool SameIdentity(ProcessInfo current, ProcessInfo recorded) {
        return current!=null && recorded!=null && current.started_ticks==recorded.started_ticks
            && String.Equals(current.executable,recorded.executable,StringComparison.OrdinalIgnoreCase);
    }
    public static void RefreshProcesses() {
        var snapshot = CreateToolhelp32Snapshot(2, 0);
        if (snapshot == new IntPtr(-1)) return;
        var table = new Dictionary<int, int>();
        try {
            var entry = new PROCESSENTRY32(); entry.size = (uint)Marshal.SizeOf(entry);
            if (Process32FirstW(snapshot, ref entry)) do {
                table[(int)entry.pid] = (int)entry.parent;
            } while (Process32NextW(snapshot, ref entry));
        } finally { CloseHandle(snapshot); }
        parents = table;
        // A former fixture PID may be reused after its app has exited. Only
        // still-live roots with the exact recorded creation time grant ownership.
        var verifiedRoots=new HashSet<int>();
        foreach(var root in roots) {
            ProcessInfo identity; long birth;
            if(rootBirths.TryGetValue(root,out birth) && ReadIdentity(root,0,out identity)
                && identity.alive && identity.started_ticks==birth)verifiedRoots.Add(root);
        }
        foreach (var pair in table) {
            if (!Ancestry(pair.Key).Any(p => verifiedRoots.Contains(p))) continue;
            ProcessInfo identity;
            // Win32 reports a disappeared/protected process as a failed query.
            // No ProcessModule getter is used; its .NET implementation raced
            // with short-lived CEF renderers even after a null/HasExited check.
            if(ReadIdentity(pair.Key,pair.Value,out identity)&&identity.alive
                &&HasVerifiedRootAncestry(identity,verifiedRoots))owned[pair.Key]=identity;
        }
    }
    public static void AddRoot(int pid) {
        if (pid < 1) throw new Exception("Invalid fixture PID.");
        ProcessInfo identity;
        if(!ReadIdentity(pid,0,out identity)||!identity.alive)throw new Exception("Fixture process identity is unavailable.");
        roots.Add(pid);rootBirths[pid]=identity.started_ticks;owned[pid]=identity;
        currentRoot = pid; currentRootWindow=IntPtr.Zero; RefreshProcesses(); Scan();
    }
    static WindowInfo Inspect(IntPtr hwnd, string source) {
        uint pid; GetWindowThreadProcessId(hwnd, out pid);
        var name = new StringBuilder(256); GetClassName(hwnd, name, name.Capacity);
        var style = GetWindowLongPtr(hwnd, -16).ToInt64() & 0xFFFFFFFFL;
        var ext = GetWindowLongPtr(hwnd, -20).ToInt64() & 0xFFFFFFFFL;
        var parent=GetParent(hwnd); var root=GetAncestor(hwnd, 2); var owner=GetWindow(hwnd, 4);
        var visible=IsWindowVisible(hwnd); var child=(style & 0x40000000L)!=0;
        RECT rect; GetWindowRect(hwnd, out rect);
        return new WindowInfo { observed_at=DateTime.UtcNow.ToString("o"), source=source, class_name=name.ToString(),
            hwnd=hwnd.ToInt64(), pid=(int)pid, ancestry=Ancestry((int)pid), parent=parent.ToInt64(), root=root.ToInt64(), owner=owner.ToInt64(),
            style=style, ex_style=ext, visible=visible, child=child, x=rect.left,y=rect.top,width=rect.right-rect.left,height=rect.bottom-rect.top,
            taskbar_eligible=visible && !child && (ext & 0x80)==0 && (owner==IntPtr.Zero || (ext & 0x40000)!=0),
            autonomous=visible && (!child || parent==IntPtr.Zero || root==hwnd) };
    }
    static void Observe(IntPtr hwnd, string source) {
        var info = Inspect(hwnd, source);
        // Chromium menus/tooltips use Chrome_WidgetWin_0; native dialogs are
        // excluded. Browser frames (including requested popups) are checked.
        if (info.class_name == "Chrome_WidgetWin_1") pending.Add(info);
    }
    public static void Scan() {
        RefreshProcesses();
        EnumWindows((hwnd, arg) => {
            try {
                Observe(hwnd, "poll:top");
                EnumChildWindows(hwnd, (child, unused) => {
                    try { Observe(child, "poll:child"); } catch(Exception error) { CallbackError("EnumChildWindows scan",error); }
                    return true;
                }, IntPtr.Zero);
            } catch(Exception error) { CallbackError("EnumWindows scan",error); }
            return true;
        }, IntPtr.Zero);
    }
    public static WindowInfo[] Drain() { var result=pending.ToArray(); pending.Clear(); return result; }
    public static ProcessInfo[] OwnedProcesses() {
        RefreshProcesses();
        foreach(var info in owned.Values) {
            ProcessInfo current;
            info.alive=ReadIdentity(info.pid,info.parent_pid,out current)&&current.alive&&SameIdentity(current,info);
            if(info.alive)info.cpu_seconds=current.cpu_seconds;
        }
        return owned.Values.ToArray();
    }
    public static WindowInfo[] Windows() {
        Scan();
        var result=new List<WindowInfo>();
        EnumWindows((hwnd,arg) => {
            try {
                uint pid; GetWindowThreadProcessId(hwnd,out pid);
                if (pid==(uint)currentRoot) {
                    result.Add(Inspect(hwnd,"snapshot:app"));
                    EnumChildWindows(hwnd,(child,unused) => {
                        try { var info=Inspect(child,"snapshot:child"); if(info.class_name=="Chrome_WidgetWin_1") result.Add(info); }
                        catch(Exception error) { CallbackError("EnumChildWindows snapshot",error); }
                        return true;
                    },IntPtr.Zero);
                } else { var info=Inspect(hwnd,"snapshot:top"); if(owned.ContainsKey(info.pid)&&info.class_name=="Chrome_WidgetWin_1")result.Add(info); }
            } catch(Exception error) { CallbackError("EnumWindows snapshot",error); }
            return true;
        },IntPtr.Zero);
        return result.ToArray();
    }
    static IntPtr AppWindow() {
        uint cachedPid;
        if(currentRootWindow!=IntPtr.Zero && IsWindow(currentRootWindow)
            && GetWindowThreadProcessId(currentRootWindow,out cachedPid)!=0 && cachedPid==(uint)currentRoot)
            return currentRootWindow;
        IntPtr result=IntPtr.Zero; long largestArea=-1;
        EnumWindows((hwnd,arg) => {
            try {
                uint pid; GetWindowThreadProcessId(hwnd,out pid);
                if(pid!=(uint)currentRoot || GetWindow(hwnd,4)!=IntPtr.Zero)return true;
                var name=new StringBuilder(128); GetClassName(hwnd,name,name.Capacity);
                if(name.ToString().IndexOf("Event Target",StringComparison.OrdinalIgnoreCase)>=0)return true;
                RECT rect; if(!GetWindowRect(hwnd,out rect))return true;
                long area=Math.Max(0,rect.right-rect.left)*(long)Math.Max(0,rect.bottom-rect.top);
                if(area>largestArea){largestArea=area;result=hwnd;}
            }
            catch(Exception error) { CallbackError("EnumWindows app handle",error); }
            return true;
        },IntPtr.Zero);
        if(result==IntPtr.Zero)throw new Exception("Fixture app HWND not found.");
        currentRootWindow=result;
        return currentRootWindow;
    }
    public static bool Minimized() { return IsIconic(AppWindow()); }
    public static object Foreground() { var hwnd=GetForegroundWindow(); uint pid; GetWindowThreadProcessId(hwnd,out pid); return new { hwnd=hwnd.ToInt64(), pid=(int)pid }; }
    public static void Minimize() { ShowWindow(AppWindow(),6); }
    public static void Restore() { ShowWindow(AppWindow(),9); }
    public static void Maximize() { ShowWindow(AppWindow(),3); }
    public static void Close() { if(!PostMessage(AppWindow(),0x10,IntPtr.Zero,IntPtr.Zero))throw new Exception("WM_CLOSE failed."); }
    public static void ClickClient(int x, int y) {
        var hwnd=AppWindow(); RECT client;
        if(!GetClientRect(hwnd,out client)||x<0||y<0||x>=client.right||y>=client.bottom)throw new Exception("Click outside fixture client.");
        if(!FocusWindow(hwnd))throw new Exception("Fixture click cannot focus its window.");
        var point=new POINT{x=x,y=y};
        if(!ClientToScreen(hwnd,ref point)||!SetCursorPos(point.x,point.y))throw new Exception("Fixture click positioning failed.");
        System.Threading.Thread.Sleep(80);
        if(GetAncestor(WindowFromPoint(point),2)!=hwnd)throw new Exception("Fixture click target is obscured by another window.");
        mouse_event(0x0002,0,0,0,UIntPtr.Zero);
        mouse_event(0x0004,0,0,0,UIntPtr.Zero);
    }
    public static void Escape() {
        if(GetAncestor(GetForegroundWindow(),2)!=AppWindow())throw new Exception("Fixture keyboard target is not foreground.");
        keybd_event(0x1B,0,0,UIntPtr.Zero);
        keybd_event(0x1B,0,2,UIntPtr.Zero);
    }
    static int GreenPixels(Bitmap bitmap) {
        int green=0;
        for(int y=0;y<bitmap.Height;y+=2)for(int x=0;x<bitmap.Width;x+=2){
            var c=bitmap.GetPixel(x,y);
            if(Math.Abs(c.R-41)<4&&Math.Abs(c.G-147)<4&&Math.Abs(c.B-93)<4)green+=4;
        }
        return green;
    }
    public static CaptureInfo Capture(string file, bool screenOnly = false) {
        if(File.Exists(file))throw new Exception("Capture destination exists.");
        var hwnd=AppWindow(); RECT rect; GetWindowRect(hwnd,out rect);
        int width=rect.right-rect.left,height=rect.bottom-rect.top;
        if(width<1||height<1||width>8192||height>8192||IsIconic(hwnd))throw new Exception("Fixture window is not capturable.");
        // Capture only our viewport (Chrome extends beyond it for cropping), before
        // PrintWindow sends WM_PRINT to CEF. Skip it if another app covers the
        // fixture, so this diagnostic never saves unrelated desktop content.
        if(!FocusWindow(hwnd))throw new Exception("Could not bring fixture app to the foreground for direct screen capture.");
        System.Threading.Thread.Sleep(120);
        var foreground=GetForegroundWindow(); uint foregroundPid; GetWindowThreadProcessId(foreground,out foregroundPid);
        RefreshProcesses();
        WindowInfo visibleViewport=null;
        EnumChildWindows(hwnd,(child,arg)=>{
            try {
                var info=Inspect(child,"capture-screen");
                if(info.class_name=="TrackContent.CefNativeViewport"&&info.visible&&info.child
                    &&info.parent==hwnd.ToInt64()&&IsVerifiedOwnedDescendantOfCurrentRoot(info.pid))
                    visibleViewport=info;
            }
            catch(Exception error) { CallbackError("EnumChildWindows desktop capture",error); }
            return true;
        },IntPtr.Zero);
        // Chrome-style surfaces (Sites) use the viewport wrapper. Alloy surfaces
        // (Tools/HyperFrames) use the verified CEF browser HWND directly as a
        // child of the same host. Prefer the wrapper when present; only use the
        // direct child when it is visibly attached to this fixture and belongs
        // to its verified process tree.
        WindowInfo captureSurface=visibleViewport;
        if(captureSurface==null) {
            EnumChildWindows(hwnd,(child,arg)=>{
                try {
                    var info=Inspect(child,"capture-screen");
                    if(info.class_name=="Chrome_WidgetWin_1"&&info.visible&&info.child
                        &&info.parent==hwnd.ToInt64()&&info.width>0&&info.height>0
                        &&info.width<=8192&&info.height<=8192
                        &&IsVerifiedOwnedDescendantOfCurrentRoot(info.pid))
                        captureSurface=info;
                }
                catch(Exception error) { CallbackError("EnumChildWindows direct CEF capture",error); }
                return true;
            },IntPtr.Zero);
        }
        var center=captureSurface==null ? new POINT{x=rect.left+width/2,y=rect.top+height/2}
            : new POINT{x=captureSurface.x+captureSurface.width/2,y=captureSurface.y+captureSurface.height/2};
        var hit=WindowFromPoint(center); var hitRoot=GetAncestor(hit,2); uint hitRootPid; GetWindowThreadProcessId(hitRoot,out hitRootPid);
        string screenPath=null;
        int screenGreen=0;
        if(captureSurface!=null && hitRoot==hwnd && hitRootPid==(uint)currentRoot) {
            screenPath=screenOnly ? file : Path.ChangeExtension(file,null)+"-screen.png";
            using(var screen=new Bitmap(captureSurface.width,captureSurface.height)) {
                using(var graphics=Graphics.FromImage(screen)) graphics.CopyFromScreen(captureSurface.x,captureSurface.y,0,0,screen.Size);
                screen.Save(screenPath,ImageFormat.Png);
                screenGreen=GreenPixels(screen);
            }
        }
        if(screenOnly) {
            if(screenPath==null)throw new Exception("Native viewport is not unobscured; no screen-pixel proof is available. viewport="+(visibleViewport==null ? "none" : visibleViewport.hwnd.ToString())+", capture_surface="+(captureSurface==null ? "none" : captureSurface.hwnd.ToString())+", capture_class="+(captureSurface==null ? "none" : captureSurface.class_name)+", hit_root_hwnd="+hitRoot.ToInt64()+", hit_root_pid="+hitRootPid+", app_hwnd="+hwnd.ToInt64()+", app_pid="+currentRoot+", foreground_pid="+foregroundPid);
            return new CaptureInfo{path=file,screen_path=screenPath,hwnd=hwnd.ToInt64(),foreground_hwnd=foreground.ToInt64(),hit_root_hwnd=hitRoot.ToInt64(),capture_surface_hwnd=captureSurface.hwnd,capture_surface_class=captureSurface.class_name,foreground_pid=(int)foregroundPid,hit_root_pid=(int)hitRootPid,screen_fixture_green_pixels=screenGreen,root_printed=false,width=captureSurface.width,height=captureSurface.height,fixture_green_pixels=screenGreen,printed_children=new long[0]};
        }
        var children=new List<long>(); bool printed; Exception captureError=null;
        using(var bitmap=new Bitmap(width,height)) {
            using(var graphics=Graphics.FromImage(bitmap)) { var dc=graphics.GetHdc(); try{printed=PrintWindow(hwnd,dc,2);}finally{graphics.ReleaseHdc(dc);} }
            // PrintWindow on the parent may omit a separately composed GPU child.
            // Print each genuine visible browser HWND into its actual Win32 rect.
            // No CDP image is inserted into this app capture.
            EnumChildWindows(hwnd,(child,arg) => {
              try {
                var info=Inspect(child,"capture");
                if(info.class_name!="Chrome_WidgetWin_1"||!info.visible||info.width<1||info.height<1||info.width>8192||info.height>8192)return true;
                using(var part=new Bitmap(info.width,info.height)) {
                    bool ok; using(var graphics=Graphics.FromImage(part)){var dc=graphics.GetHdc();try{ok=PrintWindow(child,dc,2);}finally{graphics.ReleaseHdc(dc);}}
                    if(ok){using(var graphics=Graphics.FromImage(bitmap))graphics.DrawImageUnscaled(part,info.x-rect.left,info.y-rect.top);children.Add(info.hwnd);}
                }
                return true;
              } catch(Exception error) { captureError=error; CallbackError("EnumChildWindows PrintWindow",error); return false; }
            },IntPtr.Zero);
            if(captureError!=null)throw new Exception("Browser child PrintWindow failed.",captureError);
            int green=GreenPixels(bitmap);
            bitmap.Save(file,ImageFormat.Png);
            return new CaptureInfo{path=file,screen_path=screenPath,hwnd=hwnd.ToInt64(),foreground_hwnd=foreground.ToInt64(),hit_root_hwnd=hitRoot.ToInt64(),capture_surface_hwnd=captureSurface==null ? 0 : captureSurface.hwnd,capture_surface_class=captureSurface==null ? null : captureSurface.class_name,foreground_pid=(int)foregroundPid,hit_root_pid=(int)hitRootPid,screen_fixture_green_pixels=screenGreen,root_printed=printed,width=width,height=height,fixture_green_pixels=green,printed_children=children.ToArray()};
        }
    }
    public static int[] KillRemainingFixtures() {
        RefreshProcesses(); var killed=new List<int>();
        foreach(var info in owned.Values.OrderByDescending(p=>p.pid)) {
            // Open once, verify birth and image through this handle, then use
            // that same handle for termination. PID reuse cannot retarget it.
            var handle=OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION|SYNCHRONIZE|PROCESS_TERMINATE,false,(uint)info.pid);
            if(handle==IntPtr.Zero)continue;
            try {
                ProcessInfo current;
                if(!ReadIdentity(handle,info.pid,info.parent_pid,out current)||!current.alive||!SameIdentity(current,info))continue;
                if(TerminateProcess(handle,2))killed.Add(info.pid);
                else if(WaitForSingleObject(handle,0)==WAIT_TIMEOUT)
                    throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error(),"Cannot terminate verified fixture PID "+info.pid);
            } finally {CloseHandle(handle);}
        }
        return killed.ToArray();
    }
}
'@
$eventsPath = Join-Path $Directory 'window-events.ndjson'
$encoding = New-Object Text.UTF8Encoding($false)
$writer = New-Object IO.StreamWriter($eventsPath, $false, $encoding)
$writer.AutoFlush = $true
$callbackErrorWriter = New-Object IO.StreamWriter((Join-Path $Directory 'callback-errors.ndjson'), $false, $encoding)
$callbackErrorWriter.AutoFlush = $true
$deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
$nextScan = [DateTime]::UtcNow
$stopping = $false
try {
    [BrowserWindowProbe]::Start()
    [IO.File]::WriteAllText((Join-Path $Directory 'ready.json'), (@{ started_at = [DateTime]::UtcNow.ToString('o'); hooks = @('EVENT_OBJECT_CREATE', 'EVENT_OBJECT_DESTROY', 'EVENT_OBJECT_SHOW', 'EVENT_OBJECT_HIDE') } | ConvertTo-Json -Compress), $encoding)
    while (-not $stopping -and [DateTime]::UtcNow -lt $deadline) {
        [BrowserWindowProbe]::Pump()
        if ([DateTime]::UtcNow -ge $nextScan) {
            [BrowserWindowProbe]::Scan()
            $nextScan = [DateTime]::UtcNow.AddMilliseconds(200)
        }
        foreach ($item in [BrowserWindowProbe]::Drain()) { $writer.WriteLine(($item | ConvertTo-Json -Depth 6 -Compress)) }
        foreach ($callbackError in [BrowserWindowProbe]::DrainCallbackErrors()) { $callbackErrorWriter.WriteLine((ConvertTo-Json -InputObject $callbackError -Compress)) }
        foreach ($requestFile in Get-ChildItem -LiteralPath $Directory -Filter '*.request.json') {
            # Windows scanners can briefly deny sharing after the atomic rename.
            # Retry on the next pump; a transient file lock must not abandon the GUI.
            $existingReply = Join-Path $Directory ($requestFile.Name.Replace('.request.json', '.result.json'))
            if (Test-Path -LiteralPath $existingReply) {
                try { Remove-Item -LiteralPath $requestFile.FullName } catch {
                    if ($_.Exception.GetBaseException() -isnot [IO.IOException]) { throw }
                }
                continue
            }
            try { $request = [IO.File]::ReadAllText($requestFile.FullName) | ConvertFrom-Json }
            catch {
                if ($_.Exception.GetBaseException() -is [IO.IOException]) { continue }
                throw
            }
            $reply = @{ id = $request.id; observed_at = [DateTime]::UtcNow.ToString('o'); ok = $true }
            try {
                switch ($request.action) {
                    'root' { [BrowserWindowProbe]::AddRoot([int]$request.pid) }
                    'snapshot' { $reply.windows = @([BrowserWindowProbe]::Windows()); $reply.processes = @([BrowserWindowProbe]::OwnedProcesses()); $reply.foreground = [BrowserWindowProbe]::Foreground() }
                    'capture' {
                        $capturePath = [IO.Path]::GetFullPath([string]$request.path)
                        $outputRoot = [IO.Path]::GetFullPath((Join-Path $Directory '..')) + [IO.Path]::DirectorySeparatorChar
                        if (-not $capturePath.StartsWith($outputRoot, [StringComparison]::OrdinalIgnoreCase)) { throw 'Capture must remain inside this run output.' }
                        $reply.capture = [BrowserWindowProbe]::Capture($capturePath)
                    }
                    'capture-screen' {
                        $capturePath = [IO.Path]::GetFullPath([string]$request.path)
                        $outputRoot = [IO.Path]::GetFullPath((Join-Path $Directory '..')) + [IO.Path]::DirectorySeparatorChar
                        if (-not $capturePath.StartsWith($outputRoot, [StringComparison]::OrdinalIgnoreCase)) { throw 'Capture must remain inside this run output.' }
                        $reply.capture = [BrowserWindowProbe]::Capture($capturePath, $true)
                    }
                    'minimize' { [BrowserWindowProbe]::Minimize() }
                    'restore' { [BrowserWindowProbe]::Restore() }
                    'maximize' { [BrowserWindowProbe]::Maximize() }
                    'minimized' { $reply.minimized = [BrowserWindowProbe]::Minimized() }
                    'close' { [BrowserWindowProbe]::Close() }
                    'click-client' { [BrowserWindowProbe]::ClickClient([int]$request.x, [int]$request.y) }
                    'escape' { [BrowserWindowProbe]::Escape() }
                    'cleanup' { $reply.killed_pids = @([BrowserWindowProbe]::KillRemainingFixtures()) }
                    'stop' { $stopping = $true }
                    default { throw 'Unknown fixture probe action.' }
                }
            } catch { $reply.ok = $false; $reply.error = $_.Exception.Message }
            $replyFile = Join-Path $Directory ($request.id + '.result.json')
            $replyText = $reply | ConvertTo-Json -Depth 10 -Compress
            for ($replyAttempt = 0; ; $replyAttempt++) {
                try { [IO.File]::WriteAllText($replyFile, $replyText, $encoding); break }
                catch {
                    if ($replyAttempt -ge 49 -or $_.Exception.GetBaseException() -isnot [IO.IOException]) { throw }
                    Start-Sleep -Milliseconds 20
                }
            }
            try { Remove-Item -LiteralPath $requestFile.FullName } catch {
                if ($_.Exception.GetBaseException() -isnot [IO.IOException]) { throw }
            }
        }
        Start-Sleep -Milliseconds 10
    }
    if (-not $stopping) { throw 'Window probe timed out.' }
} catch {
    $probeFailure = @{ failed_at = [DateTime]::UtcNow.ToString('o'); exception = $_.Exception.ToString(); script_stack = $_.ScriptStackTrace }
    [IO.File]::WriteAllText((Join-Path $Directory 'probe-fatal.json'), ($probeFailure | ConvertTo-Json -Depth 6), $encoding)
    [Console]::Error.WriteLine($_.Exception.ToString())
    throw
} finally {
    [BrowserWindowProbe]::Stop()
    foreach ($item in [BrowserWindowProbe]::Drain()) { $writer.WriteLine(($item | ConvertTo-Json -Depth 6 -Compress)) }
    foreach ($callbackError in [BrowserWindowProbe]::DrainCallbackErrors()) { $callbackErrorWriter.WriteLine((ConvertTo-Json -InputObject $callbackError -Compress)) }
    $writer.Dispose()
    $callbackErrorWriter.Dispose()
    [IO.File]::WriteAllText((Join-Path $Directory 'owned-processes.json'), (ConvertTo-Json -InputObject @([BrowserWindowProbe]::OwnedProcesses()) -Depth 5), $encoding)
}
