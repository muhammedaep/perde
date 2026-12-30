//! macOS penceresi: kenarsız NSWindow + WKWebView.

use std::cell::{Cell, OnceCell, RefCell};

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_quartz_core::{CATransaction, CATransform3D};
use objc2_web_kit::*;

use crate::geometry::{self, Rect};
use crate::link;
use crate::update::{self, Updater};

const HOME: &str = "https://www.youtube.com/";
const PAGE_JS: &str = include_str!("page.js");
const PLAYER_FRAME: &str = "oynatici";
const BROWSE_FRAME: &str = "gezinme";
const FILL: NSAutoresizingMaskOptions = NSAutoresizingMaskOptions::ViewWidthSizable.union(NSAutoresizingMaskOptions::ViewHeightSizable);

// ---- Web görünümü: görüntünün üstünden tutup pencereyi taşımak için ----

#[derive(Default)]
struct WebIvars {
    down: RefCell<Option<Retained<NSEvent>>>,
    drag: Cell<bool>,
    /// Bu basışla pencere taşındı; kalanı sayfaya gitmez.
    moved: Cell<bool>,
}

define_class!(
    #[unsafe(super(WKWebView))]
    #[thread_kind = MainThreadOnly]
    #[name = "PerdeWebView"]
    #[ivars = WebIvars]
    struct Web;

    impl Web {
        // Pencere arkadayken de ilk tık işe yarasın.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.ivars().drag.set(false);
            self.ivars().moved.set(false);
            self.ivars().down.replace(Some(event.copy()));
            unsafe { msg_send![super(self), mouseDown: event] }
        }

        // Sayfa "burası boş görüntü" dediyse çekme hareketi pencereyi taşır; tık gitmediği için video durmaz.
        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            if self.ivars().drag.take()
                && let (Some(window), Some(down)) = (self.window(), self.ivars().down.take())
            {
                window.performWindowDragWithEvent(&down);
                // Sayfada düğme basılı kalmasın; pencerenin dışında bırakıldığı için tık da sayılmaz.
                let up = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                    NSEventType::LeftMouseUp, NSPoint::new(-10000.0, -10000.0), NSEventModifierFlags::empty(), event.timestamp(), event.windowNumber(), None, event.eventNumber(), 1, 0.0,
                );
                if let Some(up) = up {
                    let _: () = unsafe { msg_send![super(self), mouseUp: &*up] };
                }
                self.ivars().moved.set(true);
            }
            if !self.ivars().moved.get() {
                unsafe { msg_send![super(self), mouseDragged: event] }
            }
        }

        // WebKit sayfaya bırakılan bağlantıyı açmaz; video bağlantısını pencere kendisi alır.
        #[unsafe(method(draggingEntered:))]
        fn drag_entered(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            if dragged_video(info).is_some() {
                return NSDragOperation::Copy;
            }
            unsafe { msg_send![super(self), draggingEntered: info] }
        }

        #[unsafe(method(draggingUpdated:))]
        fn drag_updated(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> NSDragOperation {
            if dragged_video(info).is_some() {
                return NSDragOperation::Copy;
            }
            unsafe { msg_send![super(self), draggingUpdated: info] }
        }

        #[unsafe(method(performDragOperation:))]
        fn dropped(&self, info: &ProtocolObject<dyn NSDraggingInfo>) -> bool {
            if let Some(url) = dragged_video(info) {
                self.load(&url);
                true
            } else {
                unsafe { msg_send![super(self), performDragOperation: info] }
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            if !self.ivars().moved.take() {
                unsafe { msg_send![super(self), mouseUp: event] }
            }
        }
    }
);

impl Web {
    fn new(mtm: MainThreadMarker, frame: NSRect, config: &WKWebViewConfiguration) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(WebIvars::default());
        unsafe { msg_send![super(this), initWithFrame: frame, configuration: config] }
    }

    fn load(&self, url: &str) {
        if let Some(url) = NSURL::URLWithString(&NSString::from_str(url)) {
            unsafe { self.loadRequest(&NSURLRequest::requestWithURL(&url)) };
        }
    }
}

// ---- Uygulama ----

#[derive(Default)]
struct Ivars {
    window: OnceCell<Retained<NSWindow>>,
    web: OnceCell<Retained<Web>>,
    /// Çekme başladığında sayfanın yerleşmiş olduğu boyut; bu sürede yalnız görüntüsü ölçeklenir.
    drawn: Cell<Option<NSSize>>,
    /// Kaçıncı çekme: eskisinden geç gelen haber yenisine karışmasın.
    resizes: Cell<u32>,
    world: OnceCell<Retained<WKContentWorld>>,
    pin_item: OnceCell<Retained<NSMenuItem>>,
    updater: OnceCell<Updater>,
    /// None: henüz hiçbir sayfa bildirmedi.
    watching: Cell<Option<bool>>,
    pinned: Cell<bool>,
    ratio: Cell<Option<f64>>,
    /// Uygulama açılırken gelen adres.
    pending: RefCell<Option<String>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PerdeDelegate"]
    #[ivars = Ivars]
    struct App;

    unsafe impl NSObjectProtocol for App {}

    unsafe impl NSApplicationDelegate for App {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _n: &NSNotification) {
            self.start();
        }

        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn quit_with_window(&self, _app: &NSApplication) -> bool {
            true
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn will_terminate(&self, _n: &NSNotification) {
            self.save_frame();
        }

        #[unsafe(method(application:openURLs:))]
        fn open_urls(&self, _app: &NSApplication, urls: &NSArray<NSURL>) {
            let found = urls.iter().find_map(|u| link::watch_url(&u.absoluteString()?.to_string()));
            if let Some(url) = found {
                if self.ivars().web.get().is_some() {
                    self.load(&url);
                } else {
                    self.ivars().pending.replace(Some(url));
                }
            }
        }
    }

    unsafe impl NSWindowDelegate for App {
        #[unsafe(method(windowWillStartLiveResize:))]
        fn live_start(&self, _n: &NSNotification) {
            self.js("window.perde?.live(true)");
            self.begin_scaling();
        }

        #[unsafe(method(windowDidResize:))]
        fn resized(&self, _n: &NSNotification) {
            self.scale_page();
        }

        #[unsafe(method(windowDidEndLiveResize:))]
        fn live_end(&self, _n: &NSNotification) {
            self.js("window.perde?.live(false)");
            self.end_scaling();
            self.save_frame();
        }

        #[unsafe(method(windowDidMove:))]
        fn moved(&self, _n: &NSNotification) {
            self.save_frame();
        }

        #[unsafe(method(windowDidExitFullScreen:))]
        fn left_full_screen(&self, _n: &NSNotification) {
            self.apply_ratio(false);
        }
    }

    unsafe impl WKScriptMessageHandler for App {
        #[unsafe(method(userContentController:didReceiveScriptMessage:))]
        fn message(&self, _c: &WKUserContentController, message: &WKScriptMessage) {
            let body = unsafe { message.body() };
            if let Some(text) = body.downcast_ref::<NSString>() {
                self.on_message(&text.to_string());
            }
        }
    }

    unsafe impl WKNavigationDelegate for App {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide(&self, _w: &WKWebView, action: &WKNavigationAction, reply: &DynBlock<dyn Fn(WKNavigationActionPolicy)>) {
            let main = unsafe { action.targetFrame() }.is_none_or(|f| unsafe { f.isMainFrame() });
            let request = unsafe { action.request() };
            let allow = !main || self.route(&request);
            reply.call((if allow { WKNavigationActionPolicy::Allow } else { WKNavigationActionPolicy::Cancel },));
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn crashed(&self, web: &WKWebView) {
            unsafe { web.reload() };
        }
    }

    unsafe impl WKUIDelegate for App {
        // Yeni pencere açılmaz: içeride kalabilecek adres aynı pencerede, gerisi asıl tarayıcıda açılır.
        #[unsafe(method_id(webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:))]
        fn popup(&self, web: &WKWebView, _c: &WKWebViewConfiguration, action: &WKNavigationAction, _f: &WKWindowFeatures) -> Option<Retained<WKWebView>> {
            let request = unsafe { action.request() };
            if self.route(&request) {
                unsafe { web.loadRequest(&request) };
            }
            None
        }
    }

    impl App {
        #[unsafe(method(perdePin:))]
        fn pin(&self, _s: Option<&AnyObject>) {
            self.set_pinned(!self.ivars().pinned.get());
        }

        #[unsafe(method(perdeUpdate:))]
        fn check_update(&self, _s: Option<&AnyObject>) {
            if let Some(updater) = self.ivars().updater.get() {
                self.window().setLevel(NSNormalWindowLevel);
                updater.check();
            }
        }

        // Güncelleme penceresi, hep üstte duran videonun arkasında kalmasın.
        #[unsafe(method(standardUserDriverWillHandleShowingUpdate:forUpdate:state:))]
        fn update_shown(&self, _handled: bool, _item: &AnyObject, _state: &AnyObject) {
            self.window().setLevel(NSNormalWindowLevel);
        }

        #[unsafe(method(standardUserDriverWillFinishUpdateSession))]
        fn update_finished(&self) {
            self.apply_level();
        }

        #[unsafe(method(perdeBrowse:))]
        fn browse(&self, _s: Option<&AnyObject>) {
            self.load(HOME);
        }

        #[unsafe(method(perdeBack:))]
        fn back(&self, _s: Option<&AnyObject>) {
            unsafe { self.web().goBack() };
        }

        #[unsafe(method(perdeReload:))]
        fn reload(&self, _s: Option<&AnyObject>) {
            unsafe { self.web().reload() };
        }

        // Panoda video bağlantısı varsa açar; yoksa sıradan yapıştırmadır (arama kutusu, giriş formu).
        #[unsafe(method(perdePaste:))]
        fn paste(&self, sender: Option<&AnyObject>) {
            let text = unsafe { NSPasteboard::generalPasteboard().stringForType(NSPasteboardTypeString) };
            match text.and_then(|t| link::watch_url(&t.to_string())) {
                Some(url) => self.load(&url),
                None => unsafe {
                    NSApplication::sharedApplication(self.mtm()).sendAction_to_from(sel!(paste:), None, sender);
                },
            }
        }
    }
);

impl App {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars::default());
        unsafe { msg_send![super(this), init] }
    }

    fn window(&self) -> &NSWindow {
        self.ivars().window.get().expect("pencere kuruldu")
    }

    fn web(&self) -> &Web {
        self.ivars().web.get().expect("web görünümü kuruldu")
    }

    fn start(&self) {
        let mtm = self.mtm();
        if let Some(updater) = Updater::start(mtm, self) {
            let _ = self.ivars().updater.set(updater);
        }
        self.build_menu();

        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1100.0, 700.0));
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), frame, style, NSBackingStoreType::Buffered, false)
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(ns_string!("Perde"));
        window.setTitlebarAppearsTransparent(true);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setBackgroundColor(Some(&NSColor::blackColor()));
        window.setTabbingMode(NSWindowTabbingMode::Disallowed);
        window.center();

        let world = unsafe { WKContentWorld::worldWithName(ns_string!("perde"), mtm) };
        let web = self.build_web(frame, &world);
        let host = NSView::initWithFrame(NSView::alloc(mtm), frame);
        host.setWantsLayer(true);
        web.setAutoresizingMask(FILL);
        host.addSubview(&web);
        window.setContentView(Some(&host));
        window.setDelegate(Some(ProtocolObject::from_ref(self)));

        let iv = self.ivars();
        let _ = iv.world.set(world);
        let _ = iv.web.set(web);
        let _ = iv.window.set(window);

        self.set_pinned(read("ustte").is_none_or(|v| v != "0"));
        self.window().makeKeyAndOrderFront(None);
        NSApplication::sharedApplication(mtm).activate();

        let from_args = std::env::args().skip(1).find_map(|a| link::watch_url(&a));
        let first = iv.pending.take().or(from_args);
        self.load(first.as_deref().unwrap_or(HOME));
    }

    fn build_web(&self, frame: NSRect, world: &WKContentWorld) -> Retained<Web> {
        let mtm = self.mtm();
        unsafe {
            let config = WKWebViewConfiguration::new(mtm);
            // Oturum diskte kalır: YouTube'a bir kez giriş yapmak yeter.
            config.setWebsiteDataStore(&WKWebsiteDataStore::defaultDataStore(mtm));
            config.setMediaTypesRequiringUserActionForPlayback(WKAudiovisualMediaTypes::None);
            // WebKit kendini yarım tanıtır; YouTube tam sürümü görmezse eski sayfayı verir.
            config.setApplicationNameForUserAgent(Some(ns_string!("Version/26.0 Safari/605.1.15")));
            config.preferences().setElementFullscreenEnabled(true);

            let content = config.userContentController();
            let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
                WKUserScript::alloc(mtm),
                &NSString::from_str(PAGE_JS),
                WKUserScriptInjectionTime::AtDocumentStart,
                true,
                world,
            );
            content.addUserScript(&script);
            content.addScriptMessageHandler_contentWorld_name(ProtocolObject::from_ref(self), world, ns_string!("perde"));

            let web = Web::new(mtm, frame, &config);
            web.setNavigationDelegate(Some(ProtocolObject::from_ref(self)));
            web.setUIDelegate(Some(ProtocolObject::from_ref(self)));
            web.setAllowsBackForwardNavigationGestures(true);
            web.setUnderPageBackgroundColor(Some(&NSColor::blackColor()));
            #[cfg(debug_assertions)]
            web.setInspectable(true);
            web
        }
    }

    fn load(&self, url: &str) {
        self.web().load(url);
    }

    fn js(&self, code: &str) {
        let iv = self.ivars();
        if let (Some(web), Some(world)) = (iv.web.get(), iv.world.get()) {
            unsafe { web.evaluateJavaScript_inFrame_inContentWorld_completionHandler(&NSString::from_str(code), None, world, None) };
        }
    }

    /// Ana sayfadaki bir gezinme bu pencerede sürsün mü? Sürmeyecekse gerekeni kendisi yapar.
    fn route(&self, request: &NSURLRequest) -> bool {
        let Some(url) = request.URL() else { return false };
        let text = url.absoluteString().map(|s| s.to_string()).unwrap_or_default();
        let scheme = url.scheme().map(|s| s.to_string().to_ascii_lowercase()).unwrap_or_default();
        if scheme == "about" {
            return true;
        }
        if scheme != "http" && scheme != "https" {
            return false;
        }
        let host = url.host().map(|h| h.to_string()).unwrap_or_default();
        let path = url.path().map(|p| p.to_string()).unwrap_or_default();
        // Kısa bağlantı, Shorts ve gömülü adres normal oynatma sayfasında açılır.
        if (!link::stays_inside(&host) || path != "/watch")
            && let Some(watch) = link::watch_url(&text)
        {
            self.load(&watch);
            return false;
        }
        if link::stays_inside(&host) {
            return true;
        }
        NSWorkspace::sharedWorkspace().openURL(&url);
        false
    }

    fn on_message(&self, text: &str) {
        let mut parts = text.split(' ');
        let kind = parts.next().unwrap_or_default();
        let mut number = || parts.next().and_then(|n| n.parse::<f64>().ok()).unwrap_or(0.0);
        match kind {
            "ready" => self.show_pinned(),
            "mode" => self.set_watching(number() == 1.0),
            "ratio" => {
                if let Some(r) = geometry::ratio(number(), number()) {
                    self.ivars().ratio.set(Some(r));
                    self.apply_ratio(true);
                }
            }
            "drag" => self.web().ivars().drag.set(true),
            "pin" => self.set_pinned(!self.ivars().pinned.get()),
            "browse" => self.load(HOME),
            "close" => self.window().performClose(None),
            _ => {}
        }
    }

    fn set_watching(&self, watching: bool) {
        let iv = self.ivars();
        if iv.watching.replace(Some(watching)) == Some(watching) {
            return;
        }
        let window = self.window();
        for b in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton] {
            if let Some(b) = window.standardWindowButton(b) {
                b.setHidden(watching);
            }
        }
        // Gezinirken başlık çubuğu sayfanın üstünde durur: düğmeler menüyü örtmez, pencere oradan taşınır.
        let mask = window.styleMask();
        let full = NSWindowStyleMask::FullSizeContentView;
        window.setStyleMask(if watching { mask | full } else { mask & !full });
        // Gezinirken sayfa okunacak kadar geniş, oynatırken en son bırakılan yerde.
        let name = if watching { PLAYER_FRAME } else { BROWSE_FRAME };
        if !watching {
            iv.ratio.set(None);
            window.setResizeIncrements(NSSize::new(1.0, 1.0)); // oran kilidini kaldırır
            window.setContentMinSize(NSSize::new(480.0, 320.0));
        }
        let fallback = if watching { NSSize::new(800.0, 450.0) } else { NSSize::new(1100.0, 700.0) };
        let now = window.frame();
        let target = read(name).map(|s| NSRectFromString(&NSString::from_str(&s))).filter(|r| r.size.width >= 100.0 && on_a_screen(self.mtm(), *r)).unwrap_or_else(|| {
            NSRect::new(
                NSPoint::new(now.origin.x + (now.size.width - fallback.width) / 2.0, now.origin.y + (now.size.height - fallback.height) / 2.0),
                fallback,
            )
        });
        if !window.styleMask().contains(NSWindowStyleMask::FullScreen) {
            window.setFrame_display(target, true);
        }
    }

    // WebKit sayfayı ayrı süreçte, pencerenin 1-2 kare gerisinden yerleştirir; hızlı çekerken kenarda boşluk kalır.
    // Oran sabit olduğundan çekme boyunca sayfa yerinde durur, son görüntüsü pencereyle aynı karede ölçeklenir.

    fn begin_scaling(&self) {
        let iv = self.ivars();
        iv.resizes.set(iv.resizes.get() + 1);
        iv.drawn.set(None);
        self.clip_page(true);
        self.scale_page();
        if iv.watching.get() == Some(true) && iv.ratio.get().is_some() {
            self.web().setAutoresizingMask(NSAutoresizingMaskOptions::empty());
            iv.drawn.set(Some(self.web().frame().size));
        }
    }

    fn end_scaling(&self) {
        let iv = self.ivars();
        if iv.drawn.get().is_none() {
            return;
        }
        let web = self.web();
        if let Some(host) = unsafe { web.superview() } {
            web.setFrame(host.bounds());
        }
        web.setAutoresizingMask(FILL);
        self.clip_page(false);
        self.scale_page();
        // Yeni yerleşim ekrana geldiği anda ölçek kalkar; arada yanlış boyda kare görünmez.
        let (this, resize) = (self.retain(), iv.resizes.get());
        let done = RcBlock::new(move || {
            if this.ivars().resizes.get() == resize {
                this.ivars().drawn.set(None);
                this.clip_page(true);
                this.scale_page();
            }
        });
        let after = sel!(_doAfterNextPresentationUpdate:);
        if web.respondsToSelector(after) {
            let _: () = unsafe { msg_send![web, _doAfterNextPresentationUpdate: &*done] };
        } else {
            done.call(());
        }
    }

    /// Küçülen web görünümü, henüz eski (büyük) boydaki görüntüyü kenarından keser; geçiş bitene dek kesmesin.
    fn clip_page(&self, on: bool) {
        if let Some(layers) = self.web().layer().and_then(|l| unsafe { l.sublayers() }) {
            layers.iter().for_each(|l| l.setMasksToBounds(on));
        }
    }

    fn scale_page(&self) {
        let iv = self.ivars();
        let Some(web) = iv.web.get() else { return };
        let Some(host) = (unsafe { web.superview() }) else { return };
        let Some(layer) = host.layer() else { return };
        let (room, page) = (host.bounds().size, web.frame().size);
        let (x, y) = iv.drawn.get().map_or((1.0, 1.0), |d| (room.width / d.width, room.height / d.height));
        // Sayfanın görüntüsü sol üstten başlar, katmanın sıfırı sol alttadır.
        let up = if iv.drawn.get().is_some() { room.height - page.height * y } else { 0.0 };
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        layer.setSublayerTransform(CATransform3D { m11: x, m12: 0.0, m13: 0.0, m14: 0.0, m21: 0.0, m22: y, m23: 0.0, m24: 0.0, m31: 0.0, m32: 0.0, m33: 1.0, m34: 0.0, m41: 0.0, m42: up, m43: 0.0, m44: 1.0 });
        CATransaction::commit();
    }

    fn apply_ratio(&self, animate: bool) {
        let iv = self.ivars();
        let (Some(r), Some(true)) = (iv.ratio.get(), iv.watching.get()) else { return };
        let window = self.window();
        if window.styleMask().contains(NSWindowStyleMask::FullScreen) {
            return;
        }
        let (w, h) = geometry::min_size(r);
        window.setContentMinSize(NSSize::new(w, h));
        window.setContentAspectRatio(NSSize::new(r, 1.0));
        let f = window.frame();
        // Oran zaten doğruysa pencere kıpırdamaz.
        if (f.size.width / f.size.height - r).abs() * f.size.height < 1.5 || window.inLiveResize() {
            return;
        }
        let Some(screen) = window.screen().or_else(|| NSScreen::mainScreen(self.mtm())) else { return };
        let to = geometry::fit_ratio(rect(f), r, rect(screen.visibleFrame()));
        window.setFrame_display_animate(NSRect::new(NSPoint::new(to.x, to.y), NSSize::new(to.w, to.h)), true, animate);
        self.save_frame();
    }

    fn save_frame(&self) {
        let iv = self.ivars();
        let (Some(window), Some(watching)) = (iv.window.get(), iv.watching.get()) else { return };
        if !window.styleMask().contains(NSWindowStyleMask::FullScreen) {
            write(if watching { PLAYER_FRAME } else { BROWSE_FRAME }, &NSString::from_rect(window.frame()).to_string());
        }
    }

    fn set_pinned(&self, on: bool) {
        self.ivars().pinned.set(on);
        let window = self.window();
        self.apply_level();
        window.setCollectionBehavior(if on {
            NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenPrimary
        } else {
            NSWindowCollectionBehavior::FullScreenPrimary
        });
        write("ustte", if on { "1" } else { "0" });
        self.show_pinned();
    }

    fn apply_level(&self) {
        self.window().setLevel(if self.ivars().pinned.get() { NSFloatingWindowLevel } else { NSNormalWindowLevel });
    }

    fn show_pinned(&self) {
        let on = self.ivars().pinned.get();
        if let Some(item) = self.ivars().pin_item.get() {
            item.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
        }
        self.js(&format!("window.perde?.pinned({on})"));
    }

    fn build_menu(&self) {
        let mtm = self.mtm();
        let bar = NSMenu::new(mtm);
        let menu = |title: &str| {
            let holder = NSMenuItem::new(mtm);
            let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
            holder.setSubmenu(Some(&menu));
            bar.addItem(&holder);
            menu
        };
        let add = |menu: &NSMenu, title: &str, action: Sel, key: &str, own: bool| {
            let item = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(title), Some(action), &NSString::from_str(key))
            };
            if own {
                unsafe { item.setTarget(Some(self)) };
            }
            menu.addItem(&item);
            item
        };

        let app = menu("Perde");
        if self.ivars().updater.get().is_some() {
            add(&app, "Güncellemeleri Denetle…", sel!(perdeUpdate:), "", true);
        }
        add(&app, "Perde'yi Gizle", sel!(hide:), "h", false);
        add(&app, "Perde'den Çık", sel!(terminate:), "q", false);

        let video = menu("Video");
        add(&video, "YouTube'a Dön", sel!(perdeBrowse:), "b", true);
        add(&video, "Geri", sel!(perdeBack:), "[", true);
        add(&video, "Yenile", sel!(perdeReload:), "r", true);

        let edit = menu("Düzen");
        add(&edit, "Geri Al", sel!(undo:), "z", false);
        add(&edit, "Kes", sel!(cut:), "x", false);
        add(&edit, "Kopyala", sel!(copy:), "c", false);
        add(&edit, "Yapıştır / Bağlantıyı Aç", sel!(perdePaste:), "v", true);
        add(&edit, "Tümünü Seç", sel!(selectAll:), "a", false);

        let window = menu("Pencere");
        let pin = add(&window, "Hep Üstte", sel!(perdePin:), "t", true);
        let _ = self.ivars().pin_item.set(pin);
        add(&window, "Küçült", sel!(performMiniaturize:), "m", false);
        add(&window, "Kapat", sel!(performClose:), "w", false);

        NSApplication::sharedApplication(mtm).setMainMenu(Some(&bar));
    }
}

fn dragged_video(info: &ProtocolObject<dyn NSDraggingInfo>) -> Option<String> {
    let board = info.draggingPasteboard();
    unsafe { [NSPasteboardTypeURL, NSPasteboardTypeString] }.into_iter().find_map(|t| link::watch_url(&board.stringForType(t)?.to_string()))
}

fn rect(r: NSRect) -> Rect {
    Rect { x: r.origin.x, y: r.origin.y, w: r.size.width, h: r.size.height }
}

/// Kayıtlı yer çıkarılmış bir ekranda kalmış olabilir.
fn on_a_screen(mtm: MainThreadMarker, r: NSRect) -> bool {
    let (x, y) = (r.origin.x + r.size.width / 2.0, r.origin.y + r.size.height / 2.0);
    NSScreen::screens(mtm).iter().any(|s| {
        let f = s.visibleFrame();
        x >= f.origin.x && x <= f.origin.x + f.size.width && y >= f.origin.y && y <= f.origin.y + f.size.height
    })
}

fn read(key: &str) -> Option<String> {
    NSUserDefaults::standardUserDefaults().stringForKey(&NSString::from_str(key)).map(|s| s.to_string())
}

fn write(key: &str, value: &str) {
    let value = NSString::from_str(value);
    unsafe { NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&value), &NSString::from_str(key)) };
}

pub fn run() {
    // Yayın betiği için: pencere açmadan, imzalı pakette güncelleyicinin yüklendiğini doğrular.
    if std::env::args().any(|a| a == "--kendini-sina") {
        let ok = update::load().is_some();
        println!("güncelleyici: {}", if ok { "yüklendi" } else { "YÜKLENEMEDİ" });
        std::process::exit(if ok { 0 } else { 1 });
    }
    let mtm = MainThreadMarker::new().expect("ana iş parçacığı");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let delegate = App::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
}
