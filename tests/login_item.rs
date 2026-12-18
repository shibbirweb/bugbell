use std::sync::Mutex;

use app::actions::sync_login_item::sync_login_item;
use app::support::errors::AppError;
use app::testing::FakeLoginItem;

#[test]
fn turning_the_setting_on_enables_the_login_item() {
    let login_item = FakeLoginItem::default();

    sync_login_item(&login_item, true).expect("sync");

    assert!(*login_item.is_enabled.lock().unwrap());
    assert_eq!(*login_item.changes.lock().unwrap(), vec![true]);
}

#[test]
fn turning_the_setting_off_disables_the_login_item() {
    let login_item = FakeLoginItem {
        is_enabled: Mutex::new(true),
        ..FakeLoginItem::default()
    };

    sync_login_item(&login_item, false).expect("sync");

    assert!(!*login_item.is_enabled.lock().unwrap());
    assert_eq!(*login_item.changes.lock().unwrap(), vec![false]);
}

#[test]
fn a_login_item_that_already_matches_is_left_alone() {
    let enabled_item = FakeLoginItem {
        is_enabled: Mutex::new(true),
        ..FakeLoginItem::default()
    };
    let disabled_item = FakeLoginItem::default();

    sync_login_item(&enabled_item, true).expect("sync enabled");
    sync_login_item(&disabled_item, false).expect("sync disabled");

    assert!(enabled_item.changes.lock().unwrap().is_empty());
    assert!(disabled_item.changes.lock().unwrap().is_empty());
}

#[test]
fn a_failed_change_is_reported_with_the_system_message() {
    let login_item = FakeLoginItem {
        fail_with: Some(AppError::LoginItem {
            message: "Failed to register app with SMAppService with status: 1".to_string(),
        }),
        ..FakeLoginItem::default()
    };

    let error = sync_login_item(&login_item, true).expect_err("the change fails");

    assert_eq!(
        error.to_string(),
        "cannot change start at login: Failed to register app with SMAppService with status: 1"
    );
}
