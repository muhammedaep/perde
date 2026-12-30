//! Sparkle güncelleyicisi. Çerçeve uygulamanın içinden çalışırken yüklenir; paketsiz (cargo run) çalışınca yoktur.

use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, msg_send};
use objc2_foundation::{NSBundle, NSString};

pub struct Updater(Retained<AnyObject>);

/// Çerçeveyi yükler. İmza ya da paket bozuksa None döner.
pub fn load() -> Option<&'static AnyClass> {
    let folder = NSBundle::mainBundle().privateFrameworksPath()?;
    let framework = NSBundle::bundleWithPath(&NSString::from_str(&format!("{folder}/Sparkle.framework")))?;
    if !unsafe { framework.load() } {
        return None;
    }
    AnyClass::get(c"SPUStandardUpdaterController")
}

impl Updater {
    /// Zamanlanmış denetimi de başlatır. `delegate`, SPUStandardUserDriverDelegate yöntemlerini karşılar.
    pub fn start(_mtm: MainThreadMarker, delegate: &AnyObject) -> Option<Self> {
        let class = load()?;
        let controller: Option<Retained<AnyObject>> = unsafe {
            let new: Allocated<AnyObject> = msg_send![class, alloc];
            msg_send![new, initWithStartingUpdater: true, updaterDelegate: None::<&AnyObject>, userDriverDelegate: delegate]
        };
        controller.map(Self)
    }

    pub fn check(&self) {
        let _: () = unsafe { msg_send![&*self.0, checkForUpdates: None::<&AnyObject>] };
    }
}
