//! Only on Linux does Bugbell choose a graphics driver.
#![cfg(target_os = "linux")]

use app::services::graphics::{Driver, should_use_opengl};

const SOFTWARE_VULKAN: Driver = Driver::Vulkan { is_software: true };
const HARDWARE_VULKAN: Driver = Driver::Vulkan { is_software: false };

#[test]
fn opengl_replaces_vulkan_that_only_draws_in_software() {
    assert!(should_use_opengl(&[SOFTWARE_VULKAN, Driver::OpenGl]));
}

#[test]
fn a_graphics_card_with_vulkan_is_used_as_before() {
    assert!(!should_use_opengl(&[HARDWARE_VULKAN, Driver::OpenGl]));
    assert!(!should_use_opengl(&[HARDWARE_VULKAN, SOFTWARE_VULKAN, Driver::OpenGl]));
}

#[test]
fn nothing_changes_without_a_choice() {
    assert!(!should_use_opengl(&[]));
    assert!(!should_use_opengl(&[SOFTWARE_VULKAN]));
    assert!(!should_use_opengl(&[Driver::OpenGl]));
}
