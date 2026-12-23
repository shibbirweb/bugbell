//! Notifications on macOS. The notification library can only report a click by blocking a thread, with a timer that asks
//! the system twice a second, for as long as the notification stays in the Notification Center. Here the system calls
//! Bugbell instead, and every notification carries what a click on it shows.

// The replacement, UNUserNotificationCenter, asks the user for permission first.
#![allow(deprecated)]

use std::time::{SystemTime, UNIX_EPOCH};

use async_channel::Sender;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::{NSString, NSUserNotification, NSUserNotificationCenter, NSUserNotificationCenterDelegate};

use crate::services::notifier::{
    NotificationTarget, NotificationText, notification_identifier, target_from_identifier,
};

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this class does not implement Drop.
    #[unsafe(super(NSObject))]
    #[ivars = Sender<NotificationTarget>]
    struct ClickReceiver;

    unsafe impl NSObjectProtocol for ClickReceiver {}

    unsafe impl NSUserNotificationCenterDelegate for ClickReceiver {
        #[unsafe(method(userNotificationCenter:didActivateNotification:))]
        fn receive_click(&self, center: &NSUserNotificationCenter, notification: &NSUserNotification) {
            let identifier = notification.identifier().map(|identifier| identifier.to_string());
            let target = target_from_identifier(&identifier.unwrap_or_default());
            let _ = self.ivars().try_send(target);
            center.removeDeliveredNotification(notification);
        }
    }
);

impl ClickReceiver {
    fn new(clicks: Sender<NotificationTarget>) -> Retained<ClickReceiver> {
        let receiver = ClickReceiver::alloc().set_ivars(clicks);
        // SAFETY: init of NSObject takes nothing and returns the object.
        unsafe { msg_send![super(receiver), init] }
    }
}

/// Call it once, at startup. The system calls the receiver on the main thread.
pub fn send_clicks_to(clicks: Sender<NotificationTarget>) {
    let receiver = ClickReceiver::new(clicks);
    let center = NSUserNotificationCenter::defaultUserNotificationCenter();
    // SAFETY: the center does not keep the receiver alive, so it is never released.
    unsafe { center.setDelegate(Some(ProtocolObject::from_ref(&*receiver))) };
    std::mem::forget(receiver);
}

pub fn show(text: &NotificationText, target: &NotificationTarget) {
    let shown_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let identifier = notification_identifier(target, shown_at);
    autoreleasepool(|_| {
        let notification = NSUserNotification::new();
        notification.setIdentifier(Some(&NSString::from_str(&identifier)));
        notification.setTitle(Some(&NSString::from_str(&text.summary)));
        notification.setInformativeText(Some(&NSString::from_str(&text.body)));
        notification.setHasActionButton(false);
        NSUserNotificationCenter::defaultUserNotificationCenter().deliverNotification(&notification);
    });
}
