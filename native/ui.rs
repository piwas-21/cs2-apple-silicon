//! Small typed AppKit bridge for arm64. Only the main thread touches Cocoa.
//! Objects created with alloc/new live for the lifetime of the single window.
use crate::{
    host, preflight,
    runtime::{Action, Kit},
};
use std::{
    cell::RefCell,
    ffi::{c_char, c_void, CString},
    mem::transmute,
    ptr::null_mut,
    sync::mpsc::{channel, Receiver, Sender},
    time::Instant,
};

type Id = *mut c_void;
const NIL: Id = null_mut();
#[link(name = "AppKit", kind = "framework")]
#[link(name = "objc")]
extern "C" {
    fn objc_getClass(n: *const c_char) -> Id;
    fn objc_allocateClassPair(base: Id, name: *const c_char, extra: usize) -> Id;
    fn objc_registerClassPair(c: Id);
    fn sel_registerName(n: *const c_char) -> Id;
    fn class_addMethod(c: Id, sel: Id, imp: *const c_void, types: *const c_char) -> bool;
    fn objc_msgSend();
}
#[link(name = "Metal", kind = "framework")]
extern "C" {
    fn MTLCreateSystemDefaultDevice() -> Id;
}
fn class(s: &str) -> Id {
    unsafe { objc_getClass(CString::new(s).unwrap().as_ptr()) }
}
fn sel(s: &str) -> Id {
    unsafe { sel_registerName(CString::new(s).unwrap().as_ptr()) }
}
// objc_msgSend must use the exact non-variadic prototype for each selector.
// CGFloat is double, NSInteger is i64 and BOOL is bool on Apple Silicon.
macro_rules! msg{
 ($o:expr,$name:expr,$ret:ty $(,$t:ty=>$a:expr)*)=>{{
 let receiver=$o;
 let selector=sel($name);
 let send=unsafe{transmute::<unsafe extern "C" fn(),unsafe extern "C" fn(Id,Id,$($t),*)->$ret>(objc_msgSend)};
 unsafe{send(receiver,selector,$($a),*)}
 }}
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Rect(f64, f64, f64, f64);
fn ns(s: &str) -> Id {
    let c = CString::new(s.replace('\0', "")).unwrap();
    msg!(class("NSString"),"stringWithUTF8String:",Id,*const c_char=>c.as_ptr())
}
fn object(c: &str) -> Id {
    msg!(class(c), "new", Id)
}
fn text(o: Id, s: &str) {
    msg!(o,"setStringValue:",(),Id=>ns(s))
}
fn enabled(o: Id, b: bool) {
    msg!(o,"setEnabled:",(),bool=>b)
}
fn hidden(o: Id, b: bool) {
    msg!(o,"setHidden:",(),bool=>b)
}
fn add(view: Id, child: Id, rect: Rect) {
    msg!(child,"setFrame:",(),Rect=>rect);
    msg!(view,"addSubview:",(),Id=>child)
}
fn label(view: Id, s: &str, r: Rect, size: f64, weight: f64, muted: bool) -> Id {
    let o = msg!(class("NSTextField"),"wrappingLabelWithString:",Id,Id=>ns(s));
    let font = msg!(class("NSFont"),"systemFontOfSize:weight:",Id,f64=>size,f64=>weight);
    msg!(o,"setFont:",(),Id=>font);
    if muted {
        let c = msg!(class("NSColor"), "secondaryLabelColor", Id);
        msg!(o,"setTextColor:",(),Id=>c)
    }
    add(view, o, r);
    o
}
fn line(v: Id, y: f64) {
    let box_ = object("NSBox");
    msg!(box_,"setBoxType:",(),usize=>2);
    add(v, box_, Rect(32., y, 616., 1.))
}
fn button(view: Id, delegate: Id, tag: i64, s: &str, r: Rect) -> Id {
    let b = msg!(class("NSButton"),"buttonWithTitle:target:action:",Id,Id=>ns(s),Id=>delegate,Id=>sel("click:"));
    msg!(b,"setTag:",(),i64=>tag);
    add(view, b, r);
    b
}
fn check(view: Id, s: &str, r: Rect) -> Id {
    let b = msg!(class("NSButton"),"checkboxWithTitle:target:action:",Id,Id=>ns(s),Id=>NIL,Id=>NIL);
    add(view, b, r);
    b
}
fn check_state(b: Id) -> bool {
    msg!(b, "state", i64) == 1
}
fn menu(app: Id) {
    let bar = object("NSMenu");
    let item = object("NSMenuItem");
    let m = object("NSMenu");
    msg!(bar,"addItem:",(),Id=>item);
    msg!(item,"setSubmenu:",(),Id=>m);
    for (title, action, key) in [
        ("About CS2Kit", "orderFrontStandardAboutPanel:", ""),
        ("Hide CS2Kit", "hide:", "h"),
        ("Quit CS2Kit", "terminate:", "q"),
    ] {
        msg!(m,"addItemWithTitle:action:keyEquivalent:",Id,Id=>ns(title),Id=>sel(action),Id=>ns(key));
    }
    msg!(app,"setMainMenu:",(),Id=>bar)
}

enum Event {
    Step(u8, String),
    Done(Action, bool, String),
}
struct Window {
    kit: Kit,
    heading: Id,
    hint: Id,
    detail: Id,
    status: Id,
    bar: Id,
    primary: Id,
    open: Id,
    repair: Id,
    restore: Id,
    stop: Id,
    proxy: Id,
    low: Id,
    practice: Id,
    logging: Id,
    cap: Id,
    report: Id,
    stats: String,
    verify: Id,
    copy: Id,
    rx: Receiver<Event>,
    tx: Sender<Event>,
    busy: bool,
    ready: bool,
    can_run: bool,
    hardware: String,
    history: String,
    last_game: bool,
}
thread_local! {static WINDOW:RefCell<Option<Window>>=const{RefCell::new(None)};}
impl Window {
    fn new(view: Id, target: Id) -> Self {
        let kit = Kit::new(std::env::var_os("HOME").unwrap_or_default().into());
        let icon = object("NSImageView");
        let app = msg!(class("NSApplication"), "sharedApplication", Id);
        let image = msg!(app, "applicationIconImage", Id);
        msg!(icon,"setImage:",(),Id=>image);
        add(view, icon, Rect(25., 442., 76., 76.));
        label(view, "CS2Kit", Rect(110., 478., 300., 37.), 27., 0.4, false);
        label(
            view,
            "Counter-Strike 2 for Apple silicon",
            Rect(111., 451., 360., 26.),
            14.,
            0.,
            true,
        );
        let copy = button(
            view,
            target,
            7,
            "Copy diagnostics",
            Rect(489., 461., 166., 34.),
        );
        let report = button(view, target, 8, "Frame report", Rect(350., 461., 132., 34.));
        line(view, 426.);
        let cpu = host::system_string(c"machdep.cpu.brand_string")
            .unwrap_or_else(|| "Unknown Mac".into());
        let os = host::system_string(c"kern.osproductversion").unwrap_or_default();
        let ram = host::memory().unwrap_or_default() >> 30;
        let free = host::free(&kit.home);
        let rosetta = preflight::rosetta();
        let metal = !unsafe { MTLCreateSystemDefaultDevice() }.is_null();
        let hardware = format!("{cpu}   ·   {ram} GiB   ·   macOS {os}");
        label(
            view,
            &hardware,
            Rect(34., 386., 618., 23.),
            15.,
            0.23,
            false,
        );
        let system = preflight::system(os.split('.').next().and_then(|s| s.parse().ok()));
        let disk = free.map_or("Storage unknown".into(), |n| {
            format!("{} GiB free", n >> 30)
        });
        let info = format!(
            "{}    ·    {}    ·    {disk}",
            if metal {
                "Metal available"
            } else {
                "No Metal device"
            },
            if rosetta {
                "Rosetta detected"
            } else {
                "Rosetta required"
            }
        );
        label(view, &info, Rect(34., 358., 620., 24.), 14., 0., true);
        line(view, 342.);
        let heading = label(view, "", Rect(34., 290., 616., 32.), 21., 0.35, false);
        let hint = label(view, "", Rect(34., 228., 612., 59.), 14., 0., true);
        let proxy = check(
            view,
            "Keep Steam proxy discovery for a managed network",
            Rect(32., 197., 550., 27.),
        );
        let low = check(view, "Use 720p", Rect(32., 197., 105., 27.));
        let practice = check(
            view,
            "Dust II practice (60 FPS + logging)",
            Rect(138., 197., 250., 27.),
        );
        let logging = check(view, "Log play", Rect(536., 197., 116., 27.));
        let cap = check(view, "Cap at 60 FPS", Rect(394., 197., 138., 27.));
        let bar = object("NSProgressIndicator");
        msg!(bar,"setIndeterminate:",(),bool=>false);
        msg!(bar,"setMaxValue:",(),f64=>100.);
        add(view, bar, Rect(34., 173., 612., 12.));
        let status = label(view, "", Rect(34., 108., 612., 56.), 14., 0.1, false);
        line(view, 99.);
        let detail = label(
            view,
            "Wine 10   ·   DXMT target 0.81   ·   Windows Steam",
            Rect(34., 62., 616., 25.),
            13.,
            0.,
            true,
        );
        let primary = button(view, target, 1, "Install Steam", Rect(484., 17., 164., 42.));
        msg!(primary,"setKeyEquivalent:",(),Id=>ns("\r"));
        let open = button(view, target, 2, "Steam", Rect(390., 21., 78., 34.));
        let repair = button(view, target, 3, "Repair", Rect(32., 21., 77., 34.));
        let restore = button(view, target, 4, "Restore", Rect(115., 21., 83., 34.));
        let stop = button(view, target, 5, "Quit Steam", Rect(204., 21., 103., 34.));
        let verify = button(view, target, 6, "Check", Rect(313., 21., 71., 34.));
        let (tx, rx) = channel();
        let can_run = metal && matches!(system, "candidate" | "unvalidated");
        let mut ui = Self {
            kit,
            heading,
            hint,
            detail,
            status,
            bar,
            primary,
            open,
            repair,
            restore,
            stop,
            proxy,
            low,
            practice,
            logging,
            cap,
            report,
            stats: String::new(),
            verify,
            copy,
            rx,
            tx,
            busy: false,
            ready: false,
            can_run,
            hardware: format!(
                "{hardware}\n{info}\nSystem {system}, storage {}",
                preflight::storage(free)
            ),
            history: String::new(),
            last_game: false,
        };
        ui.refresh();
        text(
            status,
            if !metal {
                "No usable Metal device was detected."
            } else if !can_run {
                "The Metal runtime requires macOS 15 or newer. Check Software Update before installing."
            } else if !rosetta {
                "Click Install Rosetta and follow the macOS prompt. Reopen CS2Kit when installation finishes."
            } else if ui.ready {
                "Steam is installed. If upgrading from 0.2.0, quit Steam and choose Repair."
            } else if preflight::storage(free) != "estimateMet" {
                "Allow about 90 GiB for setup and CS2. Check the latest game size in Steam."
            } else {
                "Ready to install. You can quit and retry setup without downloading verified files again."
            },
        );
        ui
    }
    fn refresh(&mut self) {
        self.ready = self.kit.installed();
        self.last_game = self.kit.game();
        let ready = self.ready;
        let game = ready && self.last_game;
        text(
            self.heading,
            if game {
                "Play Counter-Strike 2"
            } else if ready {
                "Finish setup in Steam"
            } else {
                "Set up Windows Steam"
            },
        );
        text(
            self.hint,
            if game {
                "After a logged session, quit CS2 and choose Frame report. Keep console logs private. Steam Cloud can sync settings across installations, even in practice."
            } else if ready {
                "Open Windows Steam and sign in. Select Counter-Strike 2 in your Library and click Install. Steam Cloud can sync settings across installations."
            } else {
                "Download Wine, DXMT and Steam into a separate folder on this Mac. Your existing games and macOS Steam library stay where they are. Allow about 90 GiB including CS2."
            },
        );
        let action = if !preflight::rosetta() {
            "Install Rosetta"
        } else if game {
            "Play CS2"
        } else if ready {
            "Open Steam"
        } else {
            "Install Steam"
        };
        msg!(self.primary,"setTitle:",(),Id=>ns(action));
        for o in [self.repair, self.stop, self.verify] {
            hidden(o, !ready)
        }
        hidden(self.restore, !self.kit.previous());
        hidden(self.open, !game);
        hidden(self.proxy, ready);
        hidden(self.low, !game);
        hidden(self.practice, !game);
        hidden(self.logging, !game);
        hidden(self.cap, !game);
        hidden(self.report, !game);
        hidden(self.bar, !self.busy);
        for o in [
            self.primary,
            self.open,
            self.repair,
            self.restore,
            self.stop,
            self.verify,
            self.proxy,
            self.low,
            self.practice,
            self.logging,
            self.cap,
            self.report,
        ] {
            enabled(o, !self.busy && self.can_run)
        }
    }
    fn click(&mut self, tag: i64) {
        if tag == 7 {
            let summary=format!("CS2Kit 0.2.2 arm64\n{}\nWine 10, DXMT target 0.81, support 11.23\nSteam installed {} · CS2 present {}\n{}{}",self.hardware,self.ready,self.last_game,self.history,self.stats);
            let paste = msg!(class("NSPasteboard"), "generalPasteboard", Id);
            msg!(paste, "clearContents", i64);
            msg!(paste,"setString:forType:",bool,Id=>ns(&summary),Id=>ns("public.utf8-plain-text"));
            msg!(self.copy,"setTitle:",(),Id=>ns("Copied ✓"));
            return;
        }
        if self.busy {
            return;
        }
        if !preflight::rosetta() {
            // Running a system binary under x86_64 requests Apple's own Rosetta UI.
            let _ = std::process::Command::new("/usr/bin/arch")
                .args(["-x86_64", "/usr/bin/true"])
                .spawn()
                .map(|mut c| std::thread::spawn(move || c.wait()));
            text(
                self.status,
                "Complete Apple’s Rosetta installation, then reopen CS2Kit.",
            );
            return;
        }
        let action = match tag {
            1 if !self.ready => Action::Install,
            1 if self.last_game && check_state(self.practice) => Action::Practice,
            1 if self.last_game => Action::Play {
                log: check_state(self.logging),
                cap: check_state(self.cap),
            },
            1 | 2 => Action::Open,
            3 => Action::Install,
            4 => Action::Rollback,
            5 => Action::Stop,
            6 => Action::Check,
            8 => Action::Report,
            _ => return,
        };
        self.stats.clear();
        let kit = self.kit.clone();
        let tx = self.tx.clone();
        let proxy = check_state(self.proxy);
        let low = check_state(self.low);
        self.busy = true;
        self.refresh();
        text(self.status, "Checking this installation…");
        msg!(self.bar,"setDoubleValue:",(),f64=>1.);
        msg!(self.copy,"setTitle:",(),Id=>ns("Copy diagnostics"));
        std::thread::spawn(move || {
            let t = Instant::now();
            let result = kit.run(
                action,
                &|p, m| {
                    let _ = tx.send(Event::Step(p, m.into()));
                },
                proxy,
                low,
            );
            let ok = result.is_ok();
            let m = result.unwrap_or_else(|e| format!("{e}"));
            let label = if matches!(action, Action::Play { .. }) {
                "Play".into()
            } else {
                format!("{action:?}")
            };
            let _ = tx.send(Event::Done(
                action,
                ok,
                format!("{m}\n{label} · {:.1} s", t.elapsed().as_secs_f64()),
            ));
        });
    }
    fn tick(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Step(n, m) => {
                    msg!(self.bar,"setDoubleValue:",(),f64=>n as f64);
                    text(self.status, &format!("{n}%   {m}"));
                }
                Event::Done(action, ok, m) => {
                    let (message, time) = m.rsplit_once('\n').unwrap_or((&m, ""));
                    if ok && action == Action::Report {
                        self.stats = format!("\n{message}");
                    }
                    self.history = format!("{time} · {}", if ok { "success" } else { "failed" });
                    text(self.status, message);
                    text(
                        self.detail,
                        &format!("Wine 10   ·   DXMT target 0.81   ·   {}", self.history),
                    );
                    self.busy = false;
                    self.refresh()
                }
            }
        }
        if !self.busy
            && msg!(
                msg!(class("NSApplication"), "sharedApplication", Id),
                "isActive",
                bool
            )
            && (self.ready != self.kit.installed() || self.last_game != self.kit.game())
        {
            self.refresh()
        }
    }
}
extern "C" fn click(_: Id, _: Id, sender: Id) {
    WINDOW.with(|w| {
        if let Some(ui) = w.borrow_mut().as_mut() {
            ui.click(msg!(sender, "tag", i64))
        }
    })
}
extern "C" fn tick(_: Id, _: Id, _: Id) {
    WINDOW.with(|w| {
        if let Some(ui) = w.borrow_mut().as_mut() {
            ui.tick()
        }
    })
}
extern "C" fn close(_: Id, _: Id, _: Id) -> bool {
    true
}
pub fn run() {
    let pool = object("NSAutoreleasePool");
    let app = msg!(class("NSApplication"), "sharedApplication", Id);
    msg!(app,"setActivationPolicy:",bool,i64=>0);
    let controller = unsafe {
        let c = objc_allocateClassPair(class("NSObject"), c"CS2KitController".as_ptr(), 0);
        class_addMethod(c, sel("click:"), click as *const c_void, c"v@:@".as_ptr());
        class_addMethod(c, sel("tick:"), tick as *const c_void, c"v@:@".as_ptr());
        class_addMethod(
            c,
            sel("applicationShouldTerminateAfterLastWindowClosed:"),
            close as *const c_void,
            c"B@:@".as_ptr(),
        );
        objc_registerClassPair(c);
        object("CS2KitController")
    };
    msg!(app,"setDelegate:",(),Id=>controller);
    menu(app);
    let alloc = msg!(class("NSWindow"), "alloc", Id);
    let win = msg!(alloc,"initWithContentRect:styleMask:backing:defer:",Id,Rect=>Rect(0.,0.,680.,538.),usize=>7,usize=>2,bool=>false);
    msg!(win,"setTitle:",(),Id=>ns("CS2Kit for Mac"));
    msg!(win,"setReleasedWhenClosed:",(),bool=>false);
    let view = msg!(win, "contentView", Id);
    WINDOW.with(|w| *w.borrow_mut() = Some(Window::new(view, controller)));
    msg!(class("NSTimer"),"scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:",Id,f64=>0.4,Id=>controller,Id=>sel("tick:"),Id=>NIL,bool=>true);
    msg!(win, "center", ());
    msg!(win,"makeKeyAndOrderFront:",(),Id=>NIL);
    msg!(app,"activateIgnoringOtherApps:",(),bool=>true);
    msg!(app, "run", ());
    msg!(pool, "drain", ());
}
